use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::transport::{BodyStream, HttpGet, HttpPost, HttpReply, McpError, McpTransport};

mod reader;

const MAX_WAITERS: usize = 64;
const ENDPOINT_ERROR: &str = "the server gave an address on another host";

#[derive(Clone)]
pub(crate) struct SseTransport {
    inner: Arc<dyn McpTransport>,
    timeout: Duration,
    server: String,
    state: Arc<Mutex<Shared>>,
    owner: Arc<()>,
}

pub(crate) struct Shared {
    pub(crate) endpoint: Option<String>,
    pub(crate) endpoint_waiter: Option<oneshot::Sender<OpenResult>>,
    pub(crate) waiters: Vec<Waiter>,
    pub(crate) ended: bool,
    pub(crate) task: Option<JoinHandle<()>>,
}

pub(crate) struct Waiter {
    pub(crate) id: Value,
    pub(crate) sender: oneshot::Sender<Result<Vec<u8>, McpError>>,
}

pub(crate) enum OpenFailure {
    Reply(HttpReply),
    Error(McpError),
}

type OpenResult = Result<String, OpenFailure>;

impl SseTransport {
    pub(crate) fn new(
        inner: Arc<dyn McpTransport>,
        timeout: Duration,
        server: impl Into<String>,
    ) -> Self {
        Self {
            inner,
            timeout,
            server: server.into(),
            state: Arc::new(Mutex::new(Shared {
                endpoint: None,
                endpoint_waiter: None,
                waiters: Vec::new(),
                ended: false,
                task: None,
            })),
            owner: Arc::new(()),
        }
    }

    async fn post_request(&self, request: HttpPost) -> Result<HttpReply, McpError> {
        let endpoint =
            match tokio::time::timeout(self.timeout, self.ensure_endpoint(&request)).await {
                Ok(Ok(endpoint)) => endpoint,
                Ok(Err(OpenFailure::Reply(reply))) => return Ok(reply),
                Ok(Err(OpenFailure::Error(error))) => return Err(error),
                Err(_) => {
                    self.stop();
                    return Err(McpError::Timeout {
                        server: self.server.clone(),
                    });
                }
            };
        let id = request_id(&request.body);
        let waiter = match id.clone() {
            Some(id) => Some(self.register_waiter(id)?),
            None => None,
        };
        let sent = self
            .inner
            .post(HttpPost {
                url: endpoint,
                headers: request.headers,
                body: request.body,
            })
            .await;
        let reply = match sent {
            Ok(reply) => reply,
            Err(error) => {
                self.remove_optional_waiter(id);
                return Err(safe_request_error(error, &self.server));
            }
        };
        self.complete_post(id, waiter, reply).await
    }

    async fn complete_post(
        &self,
        id: Option<Value>,
        waiter: Option<oneshot::Receiver<Result<Vec<u8>, McpError>>>,
        reply: HttpReply,
    ) -> Result<HttpReply, McpError> {
        if !(200..300).contains(&reply.status) {
            self.remove_optional_waiter(id);
            return Ok(reply);
        }
        let Some(waiter) = waiter else {
            return Ok(synthetic_reply(202, Vec::new()));
        };
        drop(reply);
        match tokio::time::timeout(self.timeout, waiter).await {
            Ok(Ok(Ok(bytes))) => Ok(synthetic_reply(200, bytes)),
            Ok(Ok(Err(error))) => Err(error),
            Ok(Err(_)) => Err(stream_ended(&self.server)),
            Err(_) => {
                self.remove_optional_waiter(id);
                Err(McpError::Timeout {
                    server: self.server.clone(),
                })
            }
        }
    }

    fn remove_optional_waiter(&self, id: Option<Value>) {
        if let Some(id) = id {
            self.remove_waiter(&id);
        }
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Opening a stream has a short locked state transition."
    )]
    async fn ensure_endpoint(&self, request: &HttpPost) -> OpenResult {
        let receiver = {
            let mut state = self.lock_state();
            if let Some(endpoint) = &state.endpoint {
                return Ok(endpoint.clone());
            }
            if state.ended || state.endpoint_waiter.is_some() {
                return Err(OpenFailure::Error(stream_ended(&self.server)));
            }
            let (sender, receiver) = oneshot::channel();
            state.endpoint_waiter = Some(sender);
            let inner = Arc::clone(&self.inner);
            let state_ref = Arc::clone(&self.state);
            let get = HttpGet {
                url: request.url.clone(),
                headers: stream_headers(&request.headers),
            };
            let server = self.server.clone();
            let task = tokio::spawn(async move {
                reader::open(inner, get, state_ref, server).await;
            });
            state.task = Some(task);
            receiver
        };
        receiver
            .await
            .unwrap_or_else(|_| Err(OpenFailure::Error(stream_ended(&self.server))))
    }

    fn register_waiter(
        &self,
        id: Value,
    ) -> Result<oneshot::Receiver<Result<Vec<u8>, McpError>>, McpError> {
        let mut state = self.lock_state();
        if state.ended {
            return Err(stream_ended(&self.server));
        }
        if state.waiters.len() >= MAX_WAITERS {
            return Err(McpError::Protocol {
                server: self.server.clone(),
                message: "too many pending requests".to_owned(),
            });
        }
        let (sender, receiver) = oneshot::channel();
        state.waiters.push(Waiter { id, sender });
        Ok(receiver)
    }

    fn remove_waiter(&self, id: &Value) {
        let mut state = self.lock_state();
        if let Some(index) = state.waiters.iter().position(|waiter| &waiter.id == id) {
            state.waiters.swap_remove(index);
        }
    }

    fn stop(&self) {
        let mut state = self.lock_state();
        state.ended = true;
        if let Some(sender) = state.endpoint_waiter.take() {
            drop(sender.send(Err(OpenFailure::Error(stream_ended(&self.server)))));
        }
        fail_waiters(&mut state, &self.server);
        if let Some(task) = state.task.take() {
            task.abort();
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, Shared> {
        match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl McpTransport for SseTransport {
    fn post(&self, request: HttpPost) -> crate::TransportFuture {
        let transport = self.clone();
        Box::pin(async move { transport.post_request(request).await })
    }

    fn delete(&self, _request: crate::HttpDelete) -> crate::TransportFuture {
        self.stop();
        Box::pin(async { Ok(synthetic_reply(200, Vec::new())) })
    }

    fn close(&self) {
        self.stop();
    }
}

impl Drop for SseTransport {
    fn drop(&mut self) {
        if Arc::strong_count(&self.owner) == 1 {
            self.stop();
        }
    }
}

pub(crate) fn stream_ended(server: &str) -> McpError {
    McpError::Network {
        server: server.to_owned(),
        message: "the event stream ended".to_owned(),
    }
}

pub(crate) fn fail_waiters(state: &mut Shared, server: &str) {
    for waiter in state.waiters.drain(..) {
        drop(waiter.sender.send(Err(stream_ended(server))));
    }
}

pub(crate) fn synthetic_reply(status: u16, bytes: Vec<u8>) -> HttpReply {
    HttpReply {
        status,
        headers: if status == 200 {
            vec![("content-type".to_owned(), "application/json".to_owned())]
        } else {
            Vec::new()
        },
        body: BodyStream::from_chunks(vec![bytes]),
    }
}

fn request_id(body: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| value.get("id").cloned())
}

fn stream_headers(headers: &[(String, String)]) -> Vec<(String, String)> {
    let mut filtered: Vec<_> = headers
        .iter()
        .filter(|(name, _)| {
            !name.eq_ignore_ascii_case("content-type")
                && !name.eq_ignore_ascii_case("mcp-session-id")
                && !name.eq_ignore_ascii_case("mcp-protocol-version")
                && !name.eq_ignore_ascii_case("accept")
        })
        .cloned()
        .collect();
    filtered.push(("Accept".to_owned(), "text/event-stream".to_owned()));
    filtered
}

fn safe_request_error(error: McpError, server: &str) -> McpError {
    match error {
        McpError::Network { .. } => McpError::Network {
            server: server.to_owned(),
            message: "request failed".to_owned(),
        },
        other => other,
    }
}
