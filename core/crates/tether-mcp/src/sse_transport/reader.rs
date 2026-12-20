use std::sync::{Arc, Mutex};

use tether_providers::sse::SseParser;

use super::{ENDPOINT_ERROR, OpenFailure, Shared, fail_waiters, stream_ended};
use crate::transport::{HttpGet, McpError, McpTransport};

#[expect(
    clippy::excessive_nesting,
    reason = "The reader handles chunks, events, endpoint setup, and message delivery."
)]
pub(super) async fn open(
    inner: Arc<dyn McpTransport>,
    request: HttpGet,
    state: Arc<Mutex<Shared>>,
    server: String,
) {
    let reply = match inner.get(request.clone()).await {
        Ok(reply) => reply,
        Err(error) => {
            finish_open(
                &state,
                OpenFailure::Error(safe_get_error(error, &server)),
                &server,
            );
            return;
        }
    };
    if !(200..300).contains(&reply.status) {
        finish_open(&state, OpenFailure::Reply(reply), &server);
        return;
    }
    let mut parser = SseParser::new();
    let mut body = reply.body;
    while let Ok(Some(chunk)) = body.next_chunk().await {
        for event in parser.push(&chunk) {
            if event.event.as_deref() == Some("endpoint") {
                let Some(endpoint) = valid_endpoint(&request.url, &event.data) else {
                    finish_open(
                        &state,
                        OpenFailure::Error(McpError::Protocol {
                            server: server.clone(),
                            message: ENDPOINT_ERROR.to_owned(),
                        }),
                        &server,
                    );
                    return;
                };
                let mut shared = lock_state(&state);
                shared.endpoint = Some(endpoint.clone());
                if let Some(sender) = shared.endpoint_waiter.take() {
                    drop(sender.send(Ok(endpoint)));
                }
                drop(shared);
            } else if event.event.as_deref() == Some("message") {
                deliver_message(&state, &event.data);
            }
        }
    }
    end_stream(&state, &server);
}

fn valid_endpoint(base: &str, text: &str) -> Option<String> {
    let base = reqwest::Url::parse(base).ok()?;
    let endpoint = base.join(text).ok()?;
    if endpoint.scheme() != "https"
        || endpoint.host() != base.host()
        || endpoint.port_or_known_default() != base.port_or_known_default()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
    {
        return None;
    }
    Some(endpoint.to_string())
}

fn deliver_message(state: &Arc<Mutex<Shared>>, data: &str) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(data) else {
        return;
    };
    let Some(id) = value.get("id") else {
        return;
    };
    let mut shared = lock_state(state);
    let Some(index) = shared.waiters.iter().position(|waiter| &waiter.id == id) else {
        return;
    };
    let waiter = shared.waiters.swap_remove(index);
    drop(waiter.sender.send(Ok(data.as_bytes().to_vec())));
}

fn finish_open(state: &Arc<Mutex<Shared>>, failure: OpenFailure, server: &str) {
    let mut shared = lock_state(state);
    shared.ended = true;
    if let Some(sender) = shared.endpoint_waiter.take() {
        drop(sender.send(Err(failure)));
    }
    fail_waiters(&mut shared, server);
    shared.task.take();
}

fn end_stream(state: &Arc<Mutex<Shared>>, server: &str) {
    let mut shared = lock_state(state);
    shared.ended = true;
    if let Some(sender) = shared.endpoint_waiter.take() {
        let error = if shared.endpoint.is_none() {
            McpError::Protocol {
                server: server.to_owned(),
                message: "the event stream ended before the endpoint".to_owned(),
            }
        } else {
            stream_ended(server)
        };
        drop(sender.send(Err(OpenFailure::Error(error))));
    }
    fail_waiters(&mut shared, server);
    shared.task.take();
}

fn lock_state(state: &Arc<Mutex<Shared>>) -> std::sync::MutexGuard<'_, Shared> {
    match state.lock() {
        Ok(state) => state,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn safe_get_error(error: McpError, server: &str) -> McpError {
    match error {
        McpError::Network { .. } => McpError::Network {
            server: server.to_owned(),
            message: "stream request failed".to_owned(),
        },
        other => other,
    }
}
