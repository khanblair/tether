use std::sync::Mutex;

use serde_json::Value;

use crate::connector::{ConnectorError, Inbound};

use super::discord_http::DiscordReply;
use super::discord_protocol::parse_response;

pub(super) fn encode_body(body: Option<Value>) -> Result<Option<Vec<u8>>, ConnectorError> {
    body.map(|value| {
        serde_json::to_vec(&value)
            .map_err(|_| ConnectorError::Protocol("could not encode Discord request".into()))
    })
    .transpose()
}

pub(super) fn parse_response_for_request(
    reply: DiscordReply,
    token: &str,
) -> Result<DiscordReply, ConnectorError> {
    parse_response(&reply, token).map(|_| reply)
}

pub(super) fn drain_events(receiver: &mut tokio::sync::mpsc::Receiver<Inbound>) -> Vec<Inbound> {
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    events
}

pub(super) fn poll_wait_result(event: Option<Inbound>) -> FirstEvent {
    event.map_or(FirstEvent::Closed, FirstEvent::Received)
}

pub(super) enum FirstEvent {
    TimedOut,
    Received(Inbound),
    Closed,
}

pub(super) fn stored_fatal(fatal: &Mutex<Option<ConnectorError>>) -> Option<ConnectorError> {
    fatal
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

pub(super) fn is_token_shape(token: &str) -> bool {
    let parts = token.split('.').collect::<Vec<_>>();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        })
}
