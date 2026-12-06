//! Telegram Bot API connector.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::connector::{
    ChatConnector, Connector, ConnectorError, ConnectorFuture, ConnectorInfo, MessageRef, Outbound,
    PollBatch,
};

#[path = "telegram_http.rs"]
mod telegram_http;
#[path = "telegram_protocol.rs"]
mod telegram_protocol;

#[cfg(test)]
use telegram_http::validate_base_url;
use telegram_http::{RESPONSE_TIMEOUT, ReqwestTelegramHttp};
pub use telegram_http::{TelegramHttp, TelegramHttpError, TelegramHttpFuture, TelegramReply};
use telegram_protocol::{
    cut_text, json_bytes, message_id, parse_poll, parse_success, poll_body, send_body,
};

const TELEGRAM_BASE_URL: &str = "https://api.telegram.org";

/// A Telegram Bot API connector.
pub struct TelegramConnector {
    token: String,
    http: Arc<dyn TelegramHttp>,
}

impl fmt::Debug for TelegramConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TelegramConnector")
            .field("id", &"telegram")
            .finish()
    }
}

impl TelegramConnector {
    /// Creates a connector that uses Telegram's production API.
    ///
    /// # Errors
    /// Returns `InvalidCredentials` when the token is not shaped like a bot
    /// token, and an error when the HTTPS client cannot be built.
    pub fn new(token: impl Into<String>) -> Result<Self, ConnectorError> {
        let token = token.into();
        if !is_bot_token_shape(&token) {
            return Err(ConnectorError::InvalidCredentials);
        }
        let http = ReqwestTelegramHttp::new(token.clone(), TELEGRAM_BASE_URL)?;
        Ok(Self {
            token,
            http: Arc::new(http),
        })
    }

    #[cfg(test)]
    pub(super) fn with_http_for_test(
        token: &str,
        base_url: &str,
        http: Arc<dyn TelegramHttp>,
    ) -> Result<Self, ConnectorError> {
        validate_base_url(base_url)?;
        Ok(Self {
            token: token.to_owned(),
            http,
        })
    }

    #[cfg(test)]
    pub(super) fn real_for_test(token: &str, base_url: &str) -> Result<Self, ConnectorError> {
        let http = ReqwestTelegramHttp::new(token.to_owned(), base_url)?;
        Ok(Self {
            token: token.to_owned(),
            http: Arc::new(http),
        })
    }

    async fn check_inner(
        &self,
        cancel: CancellationToken,
    ) -> Result<ConnectorInfo, ConnectorError> {
        let reply = self
            .request_with_cancel("getMe", json!({}), RESPONSE_TIMEOUT, cancel)
            .await?;
        let body = parse_success(&reply, &self.token)?;
        let username = body["result"]["username"]
            .as_str()
            .ok_or_else(|| self.protocol("Telegram getMe response has no username"))?;
        Ok(ConnectorInfo {
            display_name: format!("@{username}"),
        })
    }

    async fn poll_inner(
        &self,
        cursor: Option<String>,
        wait: Duration,
        cancel: CancellationToken,
    ) -> Result<PollBatch, ConnectorError> {
        let body = poll_body(cursor.as_deref(), wait)?;
        let timeout = wait.saturating_add(RESPONSE_TIMEOUT);
        let reply = self
            .request_with_cancel("getUpdates", body, timeout, cancel)
            .await?;
        parse_poll(&reply, &self.token)
    }

    async fn send_inner(&self, message: Outbound) -> Result<MessageRef, ConnectorError> {
        let body = send_body(&message)?;
        let reply = self.request("sendMessage", body, RESPONSE_TIMEOUT).await?;
        let id = message_id(&reply, &self.token)?;
        Ok(MessageRef {
            chat: message.chat,
            id,
        })
    }

    async fn edit_inner(&self, target: MessageRef, text: String) -> Result<(), ConnectorError> {
        let body = json!({
            "chat_id": target.chat.0,
            "message_id": target.id,
            "text": cut_text(&text),
            "reply_markup": {"inline_keyboard": []},
        });
        let reply = self
            .request("editMessageText", body, RESPONSE_TIMEOUT)
            .await?;
        parse_success(&reply, &self.token).map(|_| ())
    }

    async fn ack_inner(&self, action_id: String) -> Result<(), ConnectorError> {
        let body = json!({"callback_query_id": action_id});
        let reply = self
            .request("answerCallbackQuery", body, RESPONSE_TIMEOUT)
            .await?;
        parse_success(&reply, &self.token).map(|_| ())
    }

    async fn request(
        &self,
        method: &str,
        body: Value,
        timeout: Duration,
    ) -> Result<TelegramReply, ConnectorError> {
        self.http
            .post_json(method, json_bytes(&body)?, timeout)
            .await
            .map_err(|error| {
                let _ = error.message;
                ConnectorError::Offline
            })
    }

    async fn request_with_cancel(
        &self,
        method: &str,
        body: Value,
        timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<TelegramReply, ConnectorError> {
        let request = self.request(method, body, timeout);
        tokio::pin!(request);
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(ConnectorError::Cancelled),
            result = &mut request => result,
        }
    }

    fn protocol(&self, message: &str) -> ConnectorError {
        ConnectorError::Protocol(message.replace(&self.token, "[redacted]"))
    }
}

/// A bot token is `<digits>:<letters, digits, `_` or `-`>`. The token goes into
/// the request path, so any other shape (empty, `/`, `?`, `#`) is refused.
fn is_bot_token_shape(token: &str) -> bool {
    token.split_once(':').is_some_and(|(id, secret)| {
        !id.is_empty()
            && id.bytes().all(|byte| byte.is_ascii_digit())
            && !secret.is_empty()
            && secret
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    })
}

impl Connector for TelegramConnector {
    #[allow(clippy::unnecessary_literal_bound)]
    fn id(&self) -> &str {
        "telegram"
    }

    fn check(
        &self,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<ConnectorInfo, ConnectorError>> {
        Box::pin(self.check_inner(cancel))
    }
}

impl ChatConnector for TelegramConnector {
    fn poll(
        &self,
        cursor: Option<String>,
        wait: Duration,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<PollBatch, ConnectorError>> {
        Box::pin(self.poll_inner(cursor, wait, cancel))
    }

    fn send(&self, message: Outbound) -> ConnectorFuture<'_, Result<MessageRef, ConnectorError>> {
        Box::pin(self.send_inner(message))
    }

    fn edit(
        &self,
        target: &MessageRef,
        text: &str,
    ) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
        Box::pin(self.edit_inner(target.clone(), text.to_owned()))
    }

    fn ack(&self, action_id: &str) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
        Box::pin(self.ack_inner(action_id.to_owned()))
    }
}
