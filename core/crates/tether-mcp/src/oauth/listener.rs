use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

const MAX_HEAD_BYTES: usize = 8 * 1024;
const MAX_CONNECTIONS: usize = 16;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const NOT_FOUND: &[u8] =
    b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
const ACCEPTED: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\nContent-Length: 25\r\n\r\nYou can return to Tether.";

/// Errors from the loopback redirect listener.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListenerError {
    /// The listener could not bind or read a connection.
    #[error("loopback listener failed")]
    Io,
    /// The redirect did not arrive before the deadline.
    #[error("loopback listener timed out")]
    Timeout,
    /// The caller cancelled the redirect wait.
    #[error("loopback listener cancelled")]
    Cancelled,
    /// Too many connections were rejected.
    #[error("too many loopback connections")]
    TooManyConnections,
}

/// Accepts one OAuth redirect on an IPv4 loopback socket.
pub(crate) struct LoopbackListener {
    listener: TcpListener,
    port: u16,
}

impl LoopbackListener {
    /// Binds an unused IPv4 loopback port.
    pub(crate) async fn bind() -> Result<Self, ListenerError> {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(|_| ListenerError::Io)?;
        let port = listener.local_addr().map_err(|_| ListenerError::Io)?.port();
        Ok(Self { listener, port })
    }

    /// Returns the browser redirect address.
    #[must_use]
    pub(crate) fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// Waits for the first redirect accepted by `accept`.
    pub(crate) async fn wait(
        self,
        timeout: Duration,
        cancel: &CancellationToken,
        accept: &(dyn Fn(&str) -> bool + Send + Sync),
    ) -> Result<String, ListenerError> {
        tokio::time::timeout(timeout, self.wait_inner(cancel, accept))
            .await
            .map_err(|_| ListenerError::Timeout)?
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded listener loop keeps accept and read outcomes together."
    )]
    async fn wait_inner(
        self,
        cancel: &CancellationToken,
        accept: &(dyn Fn(&str) -> bool + Send + Sync),
    ) -> Result<String, ListenerError> {
        let expected_host = format!("127.0.0.1:{}", self.port);
        for _ in 0..MAX_CONNECTIONS {
            let (stream, _) = tokio::select! {
                () = cancel.cancelled() => return Err(ListenerError::Cancelled),
                result = self.listener.accept() => result.map_err(|_| ListenerError::Io)?,
            };
            let result = tokio::time::timeout(
                READ_TIMEOUT,
                handle_connection(stream, &expected_host, accept),
            )
            .await;
            let Some(query) = result.ok().and_then(Result::ok).flatten() else {
                continue;
            };
            return Ok(query);
        }
        Err(ListenerError::TooManyConnections)
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    expected_host: &str,
    accept: &(dyn Fn(&str) -> bool + Send + Sync),
) -> Result<Option<String>, ListenerError> {
    let head = read_request_head(&mut stream).await?;
    let accepted =
        head.as_deref()
            .and_then(parse_request_head)
            .and_then(|(method, target, host)| {
                let query = target.strip_prefix("/callback?")?;
                (method == "GET" && host == expected_host && accept(query))
                    .then(|| query.to_owned())
            });
    let response = if accepted.is_some() {
        ACCEPTED
    } else {
        NOT_FOUND
    };
    drop(stream.write_all(response).await);
    Ok(accepted)
}

async fn read_request_head(stream: &mut TcpStream) -> Result<Option<Vec<u8>>, ListenerError> {
    let mut bytes = Vec::with_capacity(MAX_HEAD_BYTES);
    let mut chunk = [0_u8; 512];
    loop {
        if bytes.len() == MAX_HEAD_BYTES {
            return Ok(None);
        }
        let read = stream
            .read(&mut chunk)
            .await
            .map_err(|_| ListenerError::Io)?;
        if read == 0 {
            return Ok(None);
        }
        let remaining = MAX_HEAD_BYTES - bytes.len();
        bytes.extend_from_slice(&chunk[..read.min(remaining)]);
        if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
            return Ok(Some(bytes));
        }
    }
}

fn parse_request_head(bytes: &[u8]) -> Option<(String, String, String)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let head = text.split_once("\r\n\r\n")?.0;
    let mut lines = head.split("\r\n");
    let request = lines.next()?;
    let mut parts = request.split_ascii_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    if parts.next().is_none() || parts.next().is_some() {
        return None;
    }
    let mut host = None;
    for line in lines {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("host") && host.replace(value.trim().to_owned()).is_some() {
            return None;
        }
    }
    Some((method, target, host?))
}

#[cfg(test)]
#[path = "listener_tests.rs"]
mod tests;
