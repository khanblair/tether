use serde_json::{Value, json};

use crate::connector::{ChatId, ConnectorError, Inbound, Outbound};

use super::discord_gateway::ConnectionOutcome;
use super::discord_http::DiscordReply;

const MAX_MESSAGE_CHARS: usize = 1_900;
const MAX_BUTTONS: usize = 5;
const MAX_BUTTON_DATA_CHARS: usize = 100;
const MAX_BUTTON_LABEL_CHARS: usize = 80;
const SUPPRESS_EMBEDS: u64 = 4;
const INVALID_ID_MESSAGE: &str = "Discord ID must contain 1 to 32 ASCII digits";
const INVALID_INTERACTION_TOKEN_MESSAGE: &str =
    "Discord interaction token has invalid characters or length";

pub(super) fn send_body(message: &Outbound) -> Result<Value, ConnectorError> {
    Ok(json!({
        "content": code_block(&message.text),
        "allowed_mentions": {"parse": []},
        "flags": SUPPRESS_EMBEDS,
        "components": button_rows(&message.buttons)?,
    }))
}

pub(super) fn edit_body(text: &str) -> Value {
    json!({
        "content": code_block(text),
        "allowed_mentions": {"parse": []},
        "flags": SUPPRESS_EMBEDS,
        "components": [],
    })
}

#[cfg(test)]
pub(crate) fn edit_body_for_test(text: &str) -> Value {
    edit_body(text)
}

pub(super) fn callback_body() -> Value {
    json!({"type": 6})
}

fn code_block(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut backticks = 0;
    for character in text.chars() {
        append_escaped_character(&mut escaped, &mut backticks, character);
    }
    let inner_limit = MAX_MESSAGE_CHARS - 8;
    let inner = escaped.chars().take(inner_limit).collect::<String>();
    format!("```\n{inner}\n```")
}

fn append_escaped_character(output: &mut String, backticks: &mut usize, character: char) {
    if character != '`' {
        output.push(character);
        *backticks = 0;
        return;
    }
    if *backticks == 2 {
        output.push('\u{200b}');
        *backticks = 0;
    }
    output.push(character);
    *backticks += 1;
}

pub(super) fn valid_discord_id(value: &str) -> bool {
    (1..=32).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn valid_interaction_token(value: &str) -> bool {
    value.bytes().any(|byte| byte != b'.')
        && (1..=512).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

pub(super) fn invalid_id() -> ConnectorError {
    ConnectorError::Protocol(INVALID_ID_MESSAGE.into())
}

pub(super) fn invalid_interaction_token() -> ConnectorError {
    ConnectorError::Protocol(INVALID_INTERACTION_TOKEN_MESSAGE.into())
}

fn button_rows(buttons: &[crate::connector::Button]) -> Result<Value, ConnectorError> {
    if buttons.len() > MAX_BUTTONS {
        return Err(ConnectorError::Protocol(
            "Discord messages allow at most 5 buttons".into(),
        ));
    }
    let mut components = Vec::with_capacity(buttons.len());
    for button in buttons {
        if button.data.chars().count() > MAX_BUTTON_DATA_CHARS {
            return Err(ConnectorError::Protocol(
                "Discord button data is longer than 100 characters".into(),
            ));
        }
        if button.label.chars().count() > MAX_BUTTON_LABEL_CHARS {
            return Err(ConnectorError::Protocol(
                "Discord button label is longer than 80 characters".into(),
            ));
        }
        components.push(json!({
            "type": 2,
            "style": 2,
            "label": button.label,
            "custom_id": button.data,
        }));
    }
    Ok(json!([{"type": 1, "components": components}]))
}

pub(super) fn parse_message_id(
    reply: &DiscordReply,
    token: &str,
) -> Result<String, ConnectorError> {
    let body = parse_response(reply, token)?;
    body["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| protocol_for(token, "Discord response has no message id"))
}

pub(super) fn parse_response(reply: &DiscordReply, token: &str) -> Result<Value, ConnectorError> {
    if reply.status == 401 {
        return Err(ConnectorError::InvalidCredentials);
    }
    if reply.status == 429 {
        return parse_rate_limit(&reply.body, token);
    }
    if reply.status >= 500 {
        return Err(ConnectorError::Offline);
    }
    let body = serde_json::from_slice::<Value>(&reply.body)
        .map_err(|_| protocol_for(token, "invalid Discord JSON"))?;
    if reply.status >= 400 {
        let message = body["message"]
            .as_str()
            .unwrap_or("Discord request was not successful");
        return Err(protocol_for(token, message));
    }
    Ok(body)
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn parse_rate_limit(body: &[u8], token: &str) -> Result<Value, ConnectorError> {
    let body = serde_json::from_slice::<Value>(body)
        .map_err(|_| protocol_for(token, "invalid Discord JSON"))?;
    let seconds = body["retry_after"]
        .as_f64()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .ok_or_else(|| protocol_for(token, "Discord rate limit has no retry_after"))?;
    let milliseconds = (seconds * 1_000.0).ceil();
    if milliseconds > u64::MAX as f64 {
        return Err(protocol_for(token, "Discord retry_after is too large"));
    }
    Err(ConnectorError::RateLimited {
        retry_after_ms: milliseconds as u64,
    })
}

pub(crate) fn parse_dispatch(payload: &Value) -> Option<Inbound> {
    match payload["t"].as_str()? {
        "MESSAGE_CREATE" => parse_message(&payload["d"]),
        "INTERACTION_CREATE" => parse_interaction(&payload["d"]),
        _ => None,
    }
}

fn parse_message(message: &Value) -> Option<Inbound> {
    if message["author"]["bot"].as_bool() == Some(true) {
        return None;
    }
    Some(Inbound::Message {
        chat: ChatId(message["channel_id"].as_str()?.to_owned()),
        private: message.get("guild_id").is_none(),
        text: message["content"].as_str()?.to_owned(),
    })
}

fn parse_interaction(interaction: &Value) -> Option<Inbound> {
    if interaction["type"].as_u64() != Some(3) {
        return None;
    }
    Some(Inbound::Action {
        chat: ChatId(interaction["channel_id"].as_str()?.to_owned()),
        action_id: format!(
            "{}/{}",
            interaction["id"].as_str()?,
            interaction["token"].as_str()?
        ),
        data: interaction["data"]["custom_id"].as_str()?.to_owned(),
    })
}

pub(super) fn gateway_url(url: &str) -> Result<String, ConnectorError> {
    let mut parsed = reqwest::Url::parse(url)
        .map_err(|_| ConnectorError::Protocol("Discord Gateway URL is invalid".into()))?;
    let valid_host = parsed
        .host_str()
        .is_some_and(|host| host == "gateway.discord.gg" || host.ends_with(".discord.gg"));
    if parsed.scheme() != "wss" || !valid_host {
        return Err(ConnectorError::Protocol(
            "Discord Gateway URL has an invalid host".into(),
        ));
    }
    parsed.set_query(Some("v=10&encoding=json"));
    Ok(parsed.to_string())
}

pub(super) fn protocol_for(token: &str, message: &str) -> ConnectorError {
    ConnectorError::Protocol(message.replace(token, "[redacted]"))
}

pub(super) fn gateway_close_outcome(code: u16, _reason: &str) -> ConnectionOutcome {
    match code {
        4004 => ConnectionOutcome::Fatal(ConnectorError::InvalidCredentials),
        4010..=4014 => ConnectionOutcome::Fatal(ConnectorError::Protocol(
            "Discord Gateway closed for a fatal protocol reason".into(),
        )),
        1000 | 1001 | 4007 | 4009 => ConnectionOutcome::Reconnect { resume: false },
        _ => ConnectionOutcome::Reconnect { resume: true },
    }
}

#[cfg(test)]
pub(crate) fn gateway_close_resume_for_test(code: u16) -> Option<bool> {
    match gateway_close_outcome(code, "") {
        ConnectionOutcome::Reconnect { resume } => Some(resume),
        ConnectionOutcome::Stop | ConnectionOutcome::Fatal(_) => None,
    }
}

#[cfg(test)]
pub(crate) fn gateway_url_for_test(url: &str) -> Result<String, ConnectorError> {
    gateway_url(url)
}
