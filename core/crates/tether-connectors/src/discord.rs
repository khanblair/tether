//! Discord Bot API and Gateway connector.

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::connector::{
    ChatConnector, Connector, ConnectorError, ConnectorFuture, ConnectorInfo, MessageRef, Outbound,
    PollBatch,
};

#[path = "discord_gateway.rs"]
pub(crate) mod discord_gateway;
#[path = "discord_http.rs"]
mod discord_http;
#[path = "discord_protocol.rs"]
pub(crate) mod discord_protocol;
#[path = "discord_support.rs"]
mod discord_support;
#[path = "discord_ws.rs"]
pub(crate) mod discord_ws;

use discord_gateway::{GatewayDelay, GatewayRuntime, GatewayTransportFactory};
#[cfg(test)]
use discord_http::validate_base_url;
pub use discord_http::{DiscordHttp, DiscordHttpError, DiscordHttpFuture, DiscordReply};
use discord_http::{RESPONSE_TIMEOUT, ReqwestDiscordHttp};
use discord_protocol::{
    callback_body, edit_body, invalid_id, invalid_interaction_token, parse_message_id,
    parse_response, send_body, valid_discord_id, valid_interaction_token,
};
use discord_support::{
    FirstEvent, drain_events, encode_body, is_token_shape, parse_response_for_request,
    poll_wait_result, stored_fatal,
};

const DISCORD_BASE_URL: &str = "https://discord.com/api/v10";
const MAX_BACKOFF_STEP: u32 = 6;
const MAX_BACKOFF_SECONDS: u64 = 60;

/// A Discord bot connector.
pub struct DiscordConnector {
    token: String,
    http: Arc<dyn DiscordHttp>,
    runtime: Mutex<Option<Arc<GatewayRuntime>>>,
    transport_factory: GatewayTransportFactory,
    jitter: f64,
    delay: GatewayDelay,
}

impl fmt::Debug for DiscordConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DiscordConnector")
            .field("id", &"discord")
            .finish()
    }
}

impl DiscordConnector {
    /// Creates a connector that uses Discord's production API.
    ///
    /// # Errors
    /// Returns `InvalidCredentials` when the token has an unsafe shape, or a
    /// protocol error when the HTTPS client cannot be built.
    pub fn new(token: impl Into<String>) -> Result<Self, ConnectorError> {
        let token = token.into();
        if !is_token_shape(&token) {
            return Err(ConnectorError::InvalidCredentials);
        }
        let http = ReqwestDiscordHttp::new(token.clone(), DISCORD_BASE_URL)?;
        Ok(Self::with_parts(
            token,
            Arc::new(http),
            Arc::new(discord_ws::new_transport),
            1.0,
            Arc::new(default_delay),
        ))
    }

    #[cfg(test)]
    pub(super) fn with_http_for_test(
        token: &str,
        base_url: &str,
        http: Arc<dyn DiscordHttp>,
    ) -> Result<Self, ConnectorError> {
        validate_base_url(base_url)?;
        Ok(Self::with_parts(
            token.to_owned(),
            http,
            Arc::new(discord_ws::new_transport),
            1.0,
            Arc::new(|_| Duration::ZERO),
        ))
    }

    #[cfg(test)]
    pub(super) fn real_for_test(token: &str, base_url: &str) -> Result<Self, ConnectorError> {
        let http = ReqwestDiscordHttp::new(token.to_owned(), base_url)?;
        Ok(Self::with_parts(
            token.to_owned(),
            Arc::new(http),
            Arc::new(discord_ws::new_transport),
            1.0,
            Arc::new(|_| Duration::ZERO),
        ))
    }

    #[cfg(test)]
    pub(super) fn with_gateway_for_test(
        token: &str,
        http: Arc<dyn DiscordHttp>,
        transport_factory: GatewayTransportFactory,
        jitter: f64,
        delay: GatewayDelay,
    ) -> Self {
        Self::with_parts(token.to_owned(), http, transport_factory, jitter, delay)
    }

    fn with_parts(
        token: String,
        http: Arc<dyn DiscordHttp>,
        transport_factory: GatewayTransportFactory,
        jitter: f64,
        delay: GatewayDelay,
    ) -> Self {
        Self {
            token,
            http,
            runtime: Mutex::new(None),
            transport_factory,
            jitter,
            delay,
        }
    }

    async fn check_inner(
        &self,
        cancel: CancellationToken,
    ) -> Result<ConnectorInfo, ConnectorError> {
        let reply = self
            .request_with_cancel("GET", "/users/@me", None, cancel)
            .await?;
        let body = parse_response(&reply, &self.token)?;
        let username = body["username"].as_str().ok_or_else(|| {
            ConnectorError::Protocol("Discord user response has no username".into())
        })?;
        Ok(ConnectorInfo {
            display_name: username.to_owned(),
        })
    }

    async fn poll_inner(
        &self,
        _cursor: Option<String>,
        wait: Duration,
        cancel: CancellationToken,
    ) -> Result<PollBatch, ConnectorError> {
        if cancel.is_cancelled() {
            return Err(ConnectorError::Cancelled);
        }
        let runtime = self.runtime();
        if let Some(error) = stored_fatal(&runtime.fatal) {
            return Err(error);
        }
        let mut receiver = runtime.receiver.lock().await;
        let mut events = drain_events(&mut receiver);
        if events.is_empty() {
            let first = tokio::select! {
                biased;
                () = cancel.cancelled() => return Err(ConnectorError::Cancelled),
                () = tokio::time::sleep(wait) => FirstEvent::TimedOut,
                event = receiver.recv() => poll_wait_result(event),
            };
            handle_first_event(first, &mut events, &runtime.fatal)?;
            events.extend(drain_events(&mut receiver));
        }
        drop(receiver);
        if let Some(error) = stored_fatal(&runtime.fatal) {
            return Err(error);
        }
        Ok(PollBatch {
            events,
            cursor: None,
        })
    }

    async fn send_inner(&self, message: Outbound) -> Result<MessageRef, ConnectorError> {
        if !valid_discord_id(&message.chat.0) {
            return Err(invalid_id());
        }
        let body = send_body(&message)?;
        let reply = self
            .request(
                "POST",
                &format!("/channels/{}/messages", message.chat.0),
                Some(body),
            )
            .await?;
        let id = parse_message_id(&reply, &self.token)?;
        Ok(MessageRef {
            chat: message.chat,
            id,
        })
    }

    async fn edit_inner(&self, target: MessageRef, text: String) -> Result<(), ConnectorError> {
        if !valid_discord_id(&target.chat.0) || !valid_discord_id(&target.id) {
            return Err(invalid_id());
        }
        let body = edit_body(&text);
        let path = format!("/channels/{}/messages/{}", target.chat.0, target.id);
        self.request("PATCH", &path, Some(body)).await.map(|_| ())
    }

    async fn ack_inner(&self, action_id: String) -> Result<(), ConnectorError> {
        let (id, token) = action_id
            .split_once('/')
            .ok_or_else(|| ConnectorError::Protocol("Discord action id has no token".into()))?;
        if id.is_empty() {
            return Err(invalid_id());
        }
        if token.is_empty() {
            return Err(invalid_interaction_token());
        }
        if !valid_discord_id(id) {
            return Err(invalid_id());
        }
        if !valid_interaction_token(token) {
            return Err(invalid_interaction_token());
        }
        let path = format!("/interactions/{id}/{token}/callback");
        self.request("POST", &path, Some(callback_body()))
            .await
            .map(|_| ())
    }

    pub(super) fn runtime(&self) -> Arc<GatewayRuntime> {
        let mut slot = self
            .runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(slot.get_or_insert_with(|| {
            Arc::new(GatewayRuntime::new(
                Arc::clone(&self.http),
                self.token.clone(),
                Arc::clone(&self.transport_factory),
                self.jitter,
                Arc::clone(&self.delay),
            ))
        }))
    }

    /// Returns the number of Gateway events dropped by the bounded queue.
    pub fn dropped_events(&self) -> u64 {
        self.runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map_or(0, |runtime| {
                runtime.dropped.load(std::sync::atomic::Ordering::Relaxed)
            })
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<DiscordReply, ConnectorError> {
        let body = encode_body(body)?;
        self.http
            .request(method, path, body, RESPONSE_TIMEOUT)
            .await
            .map_err(|_| ConnectorError::Offline)
            .and_then(|reply| parse_response_for_request(reply, &self.token))
    }

    async fn request_with_cancel(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        cancel: CancellationToken,
    ) -> Result<DiscordReply, ConnectorError> {
        let body = encode_body(body)?;
        let request = self.http.request(method, path, body, RESPONSE_TIMEOUT);
        tokio::pin!(request);
        let reply = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(ConnectorError::Cancelled),
            result = &mut request => result.map_err(|_| ConnectorError::Offline)?,
        };
        parse_response_for_request(reply, &self.token)
    }
}

fn handle_first_event(
    first: FirstEvent,
    events: &mut Vec<crate::connector::Inbound>,
    fatal: &Mutex<Option<ConnectorError>>,
) -> Result<(), ConnectorError> {
    match first {
        FirstEvent::TimedOut => Ok(()),
        FirstEvent::Received(event) => {
            events.push(event);
            Ok(())
        }
        FirstEvent::Closed => Err(stored_fatal(fatal).unwrap_or(ConnectorError::Offline)),
    }
}

pub(super) fn default_delay(step: u32) -> Duration {
    let seconds = 1_u64 << step.min(MAX_BACKOFF_STEP);
    Duration::from_secs(seconds.min(MAX_BACKOFF_SECONDS))
}

impl Drop for DiscordConnector {
    fn drop(&mut self) {
        if let Some(runtime) = self
            .runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            runtime.cancel.cancel();
        }
    }
}

impl Connector for DiscordConnector {
    #[allow(clippy::unnecessary_literal_bound)]
    fn id(&self) -> &str {
        "discord"
    }

    fn check(
        &self,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<ConnectorInfo, ConnectorError>> {
        Box::pin(self.check_inner(cancel))
    }
}

impl ChatConnector for DiscordConnector {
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
