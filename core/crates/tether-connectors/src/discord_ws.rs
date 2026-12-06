use futures_util::{FutureExt, SinkExt, StreamExt};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::MaybeTlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_util::sync::CancellationToken;

use super::discord_gateway::{
    ConnectionOutcome, GatewayDelay, GatewayFrame, GatewayReceiveFuture, GatewayTask,
    GatewayTransport, GatewayTransportError, GatewayTransportFuture, save_ready,
};
use super::discord_protocol::parse_dispatch;

const DIRECT_MESSAGES: u64 = 4_096;

pub(super) async fn start_connection(
    transport: &mut dyn GatewayTransport,
    task: &mut GatewayTask,
) -> Result<(tokio::time::Instant, Duration), ConnectionOutcome> {
    let hello = match receive_frame(transport, &task.cancel).await {
        Ok(GatewayFrame::Text(text)) => text,
        Ok(GatewayFrame::Closed { code, reason }) => {
            return Err(super::discord_protocol::gateway_close_outcome(
                code, &reason,
            ));
        }
        Err(()) => {
            return Err(ConnectionOutcome::Reconnect {
                resume: task.session.is_some(),
            });
        }
    };
    let Ok(hello) = serde_json::from_str::<Value>(&hello) else {
        return Err(ConnectionOutcome::Reconnect {
            resume: task.session.is_some(),
        });
    };
    if hello["op"] != 10 {
        return Err(ConnectionOutcome::Fatal(
            crate::connector::ConnectorError::Protocol("Discord Gateway did not send Hello".into()),
        ));
    }
    let interval_ms = hello["d"]["heartbeat_interval"].as_u64().unwrap_or(1_000);
    let heartbeat_interval = Duration::from_millis(interval_ms.max(1));
    let first_heartbeat = heartbeat_interval.mul_f64(task.jitter.clamp(0.0, 1.0));
    if send_authentication(transport, task, task.session.is_some())
        .await
        .is_err()
    {
        return Err(ConnectionOutcome::Reconnect {
            resume: task.session.is_some(),
        });
    }
    Ok((
        tokio::time::Instant::now() + first_heartbeat,
        heartbeat_interval,
    ))
}

pub(super) async fn handle_gateway_text(
    transport: &mut dyn GatewayTransport,
    task: &mut GatewayTask,
    text: &str,
    awaiting_ack: &mut bool,
) -> Option<ConnectionOutcome> {
    let Ok(payload) = serde_json::from_str::<Value>(text) else {
        return None;
    };
    if let Some(value) = payload["s"].as_i64() {
        task.sequence = Some(value);
    }
    match payload["op"].as_u64() {
        Some(0) if payload["t"] == "READY" => save_ready(payload.get("d"), &mut task.session)
            .err()
            .map(ConnectionOutcome::Fatal),
        Some(0) => {
            forward_dispatch(&payload, task);
            None
        }
        Some(7) => Some(ConnectionOutcome::Reconnect {
            resume: task.session.is_some(),
        }),
        Some(9) if payload["d"].as_bool() == Some(true) => Some(ConnectionOutcome::Reconnect {
            resume: task.session.is_some(),
        }),
        Some(9) => {
            task.session = None;
            if wait_for_delay(&task.delay, 1, &task.cancel).await {
                return Some(ConnectionOutcome::Stop);
            }
            if send_authentication(transport, task, false).await.is_err() {
                return Some(ConnectionOutcome::Reconnect { resume: false });
            }
            None
        }
        Some(11) => {
            *awaiting_ack = false;
            None
        }
        _ => None,
    }
}

fn forward_dispatch(payload: &Value, task: &GatewayTask) {
    let is_own_message = task.session.as_ref().is_some_and(|session| {
        payload["d"]["author"]["id"].as_str() == Some(session.bot_id.as_str())
    });
    if !is_own_message
        && let Some(event) = parse_dispatch(payload)
        && task.sender.try_send(event).is_err()
    {
        task.dropped
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

async fn send_authentication(
    transport: &mut dyn GatewayTransport,
    task: &GatewayTask,
    resume: bool,
) -> Result<(), ()> {
    if resume {
        let Some(session) = task.session.as_ref() else {
            return Err(());
        };
        send_json(
            transport,
            json!({"op": 6, "d": {"token": task.token, "session_id": session.id, "seq": task.sequence}}),
            &task.cancel,
        )
        .await
    } else {
        send_json(
            transport,
            json!({"op": 2, "d": {"token": task.token, "intents": DIRECT_MESSAGES, "properties": {"os": "android", "browser": "tether", "device": "tether"}}}),
            &task.cancel,
        )
        .await
    }
}

pub(super) async fn wait_for_delay(
    delay: &GatewayDelay,
    step: u32,
    cancel: &CancellationToken,
) -> bool {
    wait_for_delay_with_extra(delay, step, Duration::ZERO, cancel).await
}

pub(super) async fn wait_for_delay_with_extra(
    delay: &GatewayDelay,
    step: u32,
    extra: Duration,
    cancel: &CancellationToken,
) -> bool {
    let duration = delay(step.min(6))
        .saturating_add(extra)
        .min(Duration::from_secs(60));
    tokio::select! {
        biased;
        () = cancel.cancelled() => true,
        () = tokio::time::sleep(duration) => false,
    }
}

pub(super) async fn send_json(
    transport: &mut dyn GatewayTransport,
    value: Value,
    cancel: &CancellationToken,
) -> Result<(), ()> {
    let text = serde_json::to_string(&value).map_err(|_| ())?;
    let send = transport.send(text, cancel.clone());
    tokio::pin!(send);
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(()),
        result = &mut send => result.map_err(|_| ()),
    }
}

pub(super) async fn connect_transport(
    transport: &mut dyn GatewayTransport,
    url: &str,
    cancel: &CancellationToken,
) -> Result<(), ()> {
    let connect = transport.connect(url, cancel.clone());
    tokio::pin!(connect);
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(()),
        result = &mut connect => result.map_err(|_| ()),
    }
}

pub(super) async fn receive_frame(
    transport: &mut dyn GatewayTransport,
    cancel: &CancellationToken,
) -> Result<GatewayFrame, ()> {
    let receive = transport.recv(cancel.clone());
    tokio::pin!(receive);
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(()),
        result = &mut receive => result.map_err(|_| ()),
    }
}

pub(super) async fn close_transport(
    transport: &mut dyn GatewayTransport,
    code: u16,
    cancel: &CancellationToken,
) {
    let close = transport.close(code, cancel.clone());
    tokio::pin!(close);
    tokio::select! {
        biased;
        () = cancel.cancelled() => (),
        result = &mut close => drop(result),
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(super) fn new_transport() -> Box<dyn GatewayTransport> {
    Box::new(DiscordWsTransport { socket: None })
}

#[cfg(test)]
pub(crate) fn new_transport_for_test() -> Box<dyn GatewayTransport> {
    new_transport()
}

struct DiscordWsTransport {
    socket: Option<Socket>,
}

impl GatewayTransport for DiscordWsTransport {
    fn connect(&mut self, url: &str, cancel: CancellationToken) -> GatewayTransportFuture<'_> {
        let url = url.to_owned();
        Box::pin(async move {
            let connect = std::panic::AssertUnwindSafe(connect_async(url)).catch_unwind();
            tokio::pin!(connect);
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(GatewayTransportError),
                result = &mut connect => match result {
                    Ok(Ok((socket, _))) => {
                        self.socket = Some(socket);
                        Ok(())
                    }
                    Ok(Err(_)) | Err(_) => Err(GatewayTransportError),
                },
            }
        })
    }

    fn recv(&mut self, cancel: CancellationToken) -> GatewayReceiveFuture<'_> {
        Box::pin(async move {
            let socket = self.socket.as_mut().ok_or(GatewayTransportError)?;
            receive_text_or_close(socket, &cancel).await
        })
    }

    fn send(&mut self, text: String, cancel: CancellationToken) -> GatewayTransportFuture<'_> {
        Box::pin(async move {
            let socket = self.socket.as_mut().ok_or(GatewayTransportError)?;
            let send = socket.send(Message::Text(text.into()));
            tokio::pin!(send);
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(GatewayTransportError),
                result = &mut send => result.map_err(|_| GatewayTransportError),
            }
        })
    }

    fn close(&mut self, code: u16, cancel: CancellationToken) -> GatewayTransportFuture<'_> {
        Box::pin(async move {
            let socket = self.socket.as_mut().ok_or(GatewayTransportError)?;
            let close = socket.close(Some(CloseFrame {
                code: CloseCode::from(code),
                reason: "heartbeat acknowledgement missed".into(),
            }));
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(GatewayTransportError),
                result = close => result.map_err(|_| GatewayTransportError),
            }
        })
    }
}

async fn receive_text_or_close(
    socket: &mut Socket,
    cancel: &CancellationToken,
) -> Result<GatewayFrame, GatewayTransportError> {
    loop {
        let message = receive_one(socket, cancel).await?;
        match message {
            Some(Ok(Message::Text(text))) => return Ok(GatewayFrame::Text(text.to_string())),
            Some(Ok(Message::Close(frame))) => {
                let (code, reason) = close_details(frame);
                return Ok(GatewayFrame::Closed { code, reason });
            }
            Some(Ok(
                Message::Ping(_) | Message::Pong(_) | Message::Binary(_) | Message::Frame(_),
            )) => {}
            Some(Err(_)) | None => return Err(GatewayTransportError),
        }
    }
}

fn close_details(
    frame: Option<tokio_tungstenite::tungstenite::protocol::CloseFrame>,
) -> (u16, String) {
    frame.map_or((1_000, String::new()), |close| {
        (u16::from(close.code), close.reason.to_string())
    })
}

async fn receive_one(
    socket: &mut Socket,
    cancel: &CancellationToken,
) -> Result<Option<Result<Message, tokio_tungstenite::tungstenite::Error>>, GatewayTransportError> {
    let next = socket.next();
    tokio::pin!(next);
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(GatewayTransportError),
        message = &mut next => Ok(message),
    }
}
