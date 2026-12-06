use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::connector::{ConnectorError, Inbound};

use super::discord_http::DiscordHttp;
use super::discord_protocol::{gateway_close_outcome, gateway_url, parse_response, protocol_for};
use super::discord_ws::{
    close_transport, connect_transport, handle_gateway_text, receive_frame, send_json,
    start_connection, wait_for_delay, wait_for_delay_with_extra,
};

const STABLE_CONNECTION_DURATION: Duration = Duration::from_secs(60);

/// A frame returned by a Gateway transport.
#[derive(Clone, Debug)]
pub(crate) enum GatewayFrame {
    /// A text frame.
    Text(String),
    /// A closed connection and its close code.
    Closed {
        /// Gateway close code.
        code: u16,
        /// Peer-provided reason.
        reason: String,
    },
}

/// A transport error that does not expose socket details to callers.
#[derive(Clone, Debug)]
pub(crate) struct GatewayTransportError;

/// A boxed future returned by a Gateway transport method.
pub(crate) type GatewayTransportFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), GatewayTransportError>> + Send + 'a>>;

/// A boxed future returned when receiving a Gateway frame.
pub(crate) type GatewayReceiveFuture<'a> =
    Pin<Box<dyn Future<Output = Result<GatewayFrame, GatewayTransportError>> + Send + 'a>>;

/// A cancellable Gateway transport.
pub(crate) trait GatewayTransport: Send {
    /// Connects the transport to a Gateway URL.
    fn connect(&mut self, url: &str, cancel: CancellationToken) -> GatewayTransportFuture<'_>;

    /// Receives the next text or close frame.
    fn recv(&mut self, cancel: CancellationToken) -> GatewayReceiveFuture<'_>;

    /// Sends one text frame.
    fn send(&mut self, text: String, cancel: CancellationToken) -> GatewayTransportFuture<'_>;

    /// Closes the transport with a non-normal code before reconnecting.
    fn close(&mut self, _code: u16, _cancel: CancellationToken) -> GatewayTransportFuture<'_> {
        Box::pin(std::future::ready(Ok(())))
    }
}

/// A factory used to create a fresh transport after reconnects.
pub(crate) type GatewayTransportFactory = Arc<dyn Fn() -> Box<dyn GatewayTransport> + Send + Sync>;

/// The delay policy used for Gateway reconnects and invalid sessions.
pub(crate) type GatewayDelay = Arc<dyn Fn(u32) -> Duration + Send + Sync>;

pub(crate) struct GatewayRuntime {
    pub receiver: tokio::sync::Mutex<mpsc::Receiver<Inbound>>,
    pub fatal: Arc<Mutex<Option<ConnectorError>>>,
    pub cancel: CancellationToken,
    pub dropped: Arc<std::sync::atomic::AtomicU64>,
    task: JoinHandle<()>,
}

impl GatewayRuntime {
    pub(crate) fn new(
        http: Arc<dyn DiscordHttp>,
        token: String,
        transport_factory: GatewayTransportFactory,
        jitter: f64,
        delay: GatewayDelay,
    ) -> Self {
        let (sender, receiver) = mpsc::channel(256);
        let fatal = Arc::new(Mutex::new(None));
        let cancel = CancellationToken::new();
        let dropped = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let task_state = GatewayTask {
            http,
            token,
            transport_factory,
            jitter,
            delay,
            sender,
            fatal: Arc::clone(&fatal),
            cancel: cancel.clone(),
            dropped: Arc::clone(&dropped),
            session: None,
            sequence: None,
        };
        let task = tokio::spawn(run_gateway(task_state));
        Self {
            receiver: tokio::sync::Mutex::new(receiver),
            fatal,
            cancel,
            dropped,
            task,
        }
    }
}

impl Drop for GatewayRuntime {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.task.abort();
    }
}

pub(super) struct Session {
    pub(super) id: String,
    pub(super) resume_url: String,
    pub(super) bot_id: String,
}

pub(super) struct GatewayTask {
    pub(super) http: Arc<dyn DiscordHttp>,
    pub(super) token: String,
    pub(super) transport_factory: GatewayTransportFactory,
    pub(super) jitter: f64,
    pub(super) delay: GatewayDelay,
    pub(super) sender: mpsc::Sender<Inbound>,
    pub(super) fatal: Arc<Mutex<Option<ConnectorError>>>,
    pub(super) cancel: CancellationToken,
    pub(super) dropped: Arc<std::sync::atomic::AtomicU64>,
    pub(super) session: Option<Session>,
    pub(super) sequence: Option<i64>,
}

fn connection_was_stable(connected_at: tokio::time::Instant) -> bool {
    connected_at.elapsed() >= STABLE_CONNECTION_DURATION
}

fn reset_attempt_after_stable_connection(attempt: &mut u32, connected_at: tokio::time::Instant) {
    if connection_was_stable(connected_at) {
        *attempt = 0;
    }
}

#[cfg(test)]
pub(crate) fn reset_attempt_after_stable_connection_for_test(
    attempt: &mut u32,
    connected_at: tokio::time::Instant,
) {
    reset_attempt_after_stable_connection(attempt, connected_at);
}

async fn run_gateway(mut task: GatewayTask) {
    let Some(mut url) = fetch_gateway_url_with_retries(&task).await else {
        return;
    };
    let mut reconnect_attempt: u32 = 0;

    loop {
        if task.cancel.is_cancelled() {
            return;
        }
        let mut transport = (task.transport_factory)();
        let connect_failed = connect_transport(&mut *transport, &url, &task.cancel)
            .await
            .is_err();
        if connect_failed && backoff_after_failure(&task, &mut reconnect_attempt).await {
            return;
        }
        if connect_failed {
            continue;
        }
        let connected_at = tokio::time::Instant::now();
        let outcome = run_connection(&mut *transport, &mut task).await;
        reset_attempt_after_stable_connection(&mut reconnect_attempt, connected_at);
        let reconnect = match &outcome {
            ConnectionOutcome::Reconnect { resume } => Some(*resume),
            _ => None,
        };
        let should_stop = match reconnect {
            Some(resume) => {
                prepare_reconnect(&mut task, resume, &mut url, &mut reconnect_attempt).await
            }
            None => false,
        };
        if should_stop {
            return;
        }
        if reconnect.is_some() {
            continue;
        }
        if matches!(&outcome, ConnectionOutcome::Stop) {
            return;
        }
        if let ConnectionOutcome::Fatal(error) = outcome {
            store_fatal(&task.fatal, error);
            return;
        }
    }
}

async fn backoff_after_failure(task: &GatewayTask, attempt: &mut u32) -> bool {
    *attempt = attempt.saturating_add(1);
    wait_for_delay(&task.delay, *attempt, &task.cancel).await
}

async fn prepare_reconnect(
    task: &mut GatewayTask,
    resume: bool,
    url: &mut String,
    attempt: &mut u32,
) -> bool {
    let resume = resume && task.session.is_some();
    if !resume {
        task.session = None;
        task.sequence = None;
    }
    let Some(next) = reconnect_url(task, resume).await else {
        return true;
    };
    *url = next;
    *attempt = attempt.saturating_add(1);
    wait_for_delay(&task.delay, *attempt, &task.cancel).await
}

async fn reconnect_url(task: &GatewayTask, resume: bool) -> Option<String> {
    if resume {
        return task
            .session
            .as_ref()
            .map(|session| session.resume_url.clone());
    }
    fetch_gateway_url_with_retries(task).await
}

async fn fetch_gateway_url_with_retries(task: &GatewayTask) -> Option<String> {
    let mut attempt: u32 = 0;
    loop {
        match fetch_gateway_url(&task.http, &task.token, &task.cancel).await {
            Ok(url) => return Some(url),
            Err(ConnectorError::Cancelled) => return None,
            Err(error) => {
                let retry_after = retry_after_or_store_fatal(task, error)?;
                attempt = attempt.saturating_add(1);
                wait_for_gateway_retry(task, attempt, retry_after).await?;
            }
        }
    }
}

async fn wait_for_gateway_retry(
    task: &GatewayTask,
    attempt: u32,
    retry_after: Duration,
) -> Option<()> {
    (!wait_for_delay_with_extra(&task.delay, attempt, retry_after, &task.cancel).await)
        .then_some(())
}

fn retry_after_or_store_fatal(task: &GatewayTask, error: ConnectorError) -> Option<Duration> {
    let retry_after = gateway_retry_after(&error);
    if retry_after.is_none() {
        store_fatal(&task.fatal, error);
    }
    retry_after
}

fn gateway_retry_after(error: &ConnectorError) -> Option<Duration> {
    match error {
        ConnectorError::Offline => Some(Duration::ZERO),
        ConnectorError::RateLimited { retry_after_ms } => {
            Some(Duration::from_millis((*retry_after_ms).min(60_000)))
        }
        _ => None,
    }
}

async fn fetch_gateway_url(
    http: &Arc<dyn DiscordHttp>,
    token: &str,
    cancel: &CancellationToken,
) -> Result<String, ConnectorError> {
    let request = http.request("GET", "/gateway/bot", None, Duration::from_secs(10));
    tokio::pin!(request);
    let reply = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(ConnectorError::Cancelled),
        result = &mut request => result.map_err(|_| ConnectorError::Offline)?,
    };
    let body = parse_response(&reply, token)?;
    let url = body["url"]
        .as_str()
        .ok_or_else(|| protocol_for(token, "Discord Gateway response has no URL"))?;
    gateway_url(url)
}

pub(super) enum ConnectionOutcome {
    Stop,
    Fatal(ConnectorError),
    Reconnect { resume: bool },
}

async fn run_connection(
    transport: &mut dyn GatewayTransport,
    task: &mut GatewayTask,
) -> ConnectionOutcome {
    let (mut heartbeat_due, heartbeat_interval) = match start_connection(transport, task).await {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let mut awaiting_ack = false;

    loop {
        tokio::select! {
            biased;
            () = task.cancel.cancelled() => return ConnectionOutcome::Stop,
            () = tokio::time::sleep_until(heartbeat_due) => {
                if awaiting_ack {
                    close_transport(transport, 4_000, &task.cancel).await;
                    return ConnectionOutcome::Reconnect { resume: task.session.is_some() };
                }
                let heartbeat = json!({"op": 1, "d": task.sequence});
                if send_json(transport, heartbeat, &task.cancel).await.is_err() {
                    return ConnectionOutcome::Reconnect { resume: task.session.is_some() };
                }
                awaiting_ack = true;
                heartbeat_due += heartbeat_interval;
            }
            frame = receive_frame(transport, &task.cancel) => {
                match frame {
                    Ok(GatewayFrame::Closed { code, reason }) => return gateway_close_outcome(code, &reason),
                    Ok(GatewayFrame::Text(text)) => {
                        if let Some(outcome) = handle_gateway_text(transport, task, &text, &mut awaiting_ack).await {
                            return outcome;
                        }
                    }
                    Err(()) => return ConnectionOutcome::Reconnect { resume: task.session.is_some() },
                }
            }
        }
    }
}

pub(super) fn save_ready(
    payload: Option<&Value>,
    session: &mut Option<Session>,
) -> Result<(), ConnectorError> {
    let payload =
        payload.ok_or_else(|| ConnectorError::Protocol("Discord READY has no data".into()))?;
    let id = payload["session_id"]
        .as_str()
        .ok_or_else(|| ConnectorError::Protocol("Discord READY has no session id".into()))?;
    let resume = payload["resume_gateway_url"]
        .as_str()
        .ok_or_else(|| ConnectorError::Protocol("Discord READY has no resume URL".into()))?;
    let bot_id = payload["user"]["id"]
        .as_str()
        .ok_or_else(|| ConnectorError::Protocol("Discord READY has no bot user id".into()))?;
    *session = Some(Session {
        id: id.to_owned(),
        resume_url: gateway_url(resume)?,
        bot_id: bot_id.to_owned(),
    });
    Ok(())
}

fn store_fatal(fatal: &Mutex<Option<ConnectorError>>, error: ConnectorError) {
    let mut slot = fatal
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *slot = Some(error);
}
