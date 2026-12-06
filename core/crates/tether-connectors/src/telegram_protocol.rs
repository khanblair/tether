use std::time::Duration;

use serde_json::{Value, json};

use crate::connector::{ChatId, ConnectorError, Inbound, Outbound, PollBatch};

use super::telegram_http::TelegramReply;

const MAX_POLL_SECONDS: u64 = 50;
const MAX_MESSAGE_CHARS: usize = 3_500;
const MAX_CALLBACK_BYTES: usize = 64;

pub(super) fn poll_body(cursor: Option<&str>, wait: Duration) -> Result<Value, ConnectorError> {
    let mut body = json!({
        "timeout": wait.as_secs().min(MAX_POLL_SECONDS),
        "allowed_updates": ["message", "callback_query"],
    });
    if let Some(cursor) = cursor {
        let cursor = cursor
            .parse::<i64>()
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| ConnectorError::Protocol("invalid Telegram cursor".into()))?;
        body["offset"] = json!(cursor);
    }
    Ok(body)
}

pub(super) fn send_body(message: &Outbound) -> Result<Value, ConnectorError> {
    let mut keyboard = Vec::with_capacity(message.buttons.len());
    for button in &message.buttons {
        if button.data.len() > MAX_CALLBACK_BYTES {
            return Err(ConnectorError::Protocol(
                "Telegram callback data is longer than 64 bytes".into(),
            ));
        }
        keyboard.push(vec![json!({
            "text": button.label,
            "callback_data": button.data,
        })]);
    }
    Ok(json!({
        "chat_id": message.chat.0,
        "text": cut_text(&message.text),
        "reply_markup": {"inline_keyboard": keyboard},
    }))
}

pub(super) fn cut_text(text: &str) -> String {
    text.chars().take(MAX_MESSAGE_CHARS).collect()
}

pub(super) fn json_bytes(body: &Value) -> Result<Vec<u8>, ConnectorError> {
    serde_json::to_vec(&body)
        .map_err(|_| ConnectorError::Protocol("could not encode Telegram request".into()))
}

pub(super) fn parse_poll(reply: &TelegramReply, token: &str) -> Result<PollBatch, ConnectorError> {
    let body = parse_success(reply, token)?;
    let updates = body["result"]
        .as_array()
        .ok_or_else(|| protocol_for(token, "Telegram getUpdates response has no result"))?;
    let mut events = Vec::new();
    let mut highest = None;
    for update in updates {
        let Some(update_id) = update["update_id"].as_i64() else {
            continue;
        };
        highest = Some(highest.map_or(update_id, |value: i64| value.max(update_id)));
        if let Some(event) = parse_update(update) {
            events.push(event);
        }
    }
    Ok(PollBatch {
        events,
        cursor: highest.map(|value| value.to_string()),
    })
}

fn parse_update(update: &Value) -> Option<Inbound> {
    if let Some(message) = update.get("message") {
        return parse_message(message);
    }
    update.get("callback_query").and_then(parse_callback)
}

fn parse_message(message: &Value) -> Option<Inbound> {
    let text = message.get("text")?.as_str()?.to_owned();
    let chat = message.get("chat")?;
    let chat_id = json_chat_id(chat.get("id")?)?;
    Some(Inbound::Message {
        chat: ChatId(chat_id),
        private: chat.get("type")?.as_str()? == "private",
        text,
    })
}

fn parse_callback(callback: &Value) -> Option<Inbound> {
    let action_id = callback.get("id")?.as_str()?.to_owned();
    let data = callback.get("data")?.as_str()?.to_owned();
    let chat_id = json_chat_id(callback.get("message")?.get("chat")?.get("id")?)?;
    Some(Inbound::Action {
        chat: ChatId(chat_id),
        action_id,
        data,
    })
}

fn json_chat_id(value: &Value) -> Option<String> {
    value
        .as_i64()
        .map(|number| number.to_string())
        .or_else(|| value.as_u64().map(|number| number.to_string()))
}

pub(super) fn message_id(reply: &TelegramReply, token: &str) -> Result<String, ConnectorError> {
    let body = parse_success(reply, token)?;
    json_chat_id(&body["result"]["message_id"])
        .ok_or_else(|| protocol_for(token, "Telegram sendMessage response has no message id"))
}

pub(super) fn parse_success(reply: &TelegramReply, token: &str) -> Result<Value, ConnectorError> {
    let status = reply.status;
    if status == 401 || status == 404 {
        return Err(ConnectorError::InvalidCredentials);
    }
    if status == 409 {
        return Err(ConnectorError::Conflict);
    }
    if status == 429 {
        return parse_rate_limit(&reply.body, token);
    }
    if status >= 500 {
        return Err(ConnectorError::Offline);
    }
    let body = serde_json::from_slice::<Value>(&reply.body)
        .map_err(|_| protocol_for(token, "invalid Telegram JSON"))?;
    if body["ok"] != true {
        let description = body["description"]
            .as_str()
            .unwrap_or("Telegram response was not successful");
        return Err(protocol_for(token, description));
    }
    Ok(body)
}

fn parse_rate_limit(body: &[u8], token: &str) -> Result<Value, ConnectorError> {
    let body = serde_json::from_slice::<Value>(body)
        .map_err(|_| protocol_for(token, "invalid Telegram JSON"))?;
    let seconds = body["parameters"]["retry_after"]
        .as_u64()
        .ok_or_else(|| protocol_for(token, "Telegram rate limit has no retry_after"))?;
    let retry_after_ms = seconds
        .checked_mul(1_000)
        .ok_or_else(|| protocol_for(token, "Telegram retry_after is too large"))?;
    Err(ConnectorError::RateLimited { retry_after_ms })
}

fn protocol_for(token: &str, message: &str) -> ConnectorError {
    ConnectorError::Protocol(message.replace(token, "[redacted]"))
}
