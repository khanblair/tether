//! JSON-RPC session operations for MCP stdio servers.

use serde_json::{Value, json};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::stdio::MAX_LINE_BYTES;
use crate::transport::McpError;
use crate::versions::{FALLBACK_VERSION, LEGACY_VERSION};
use crate::{McpServer, McpSession};

use crate::modern_stdio;

impl McpSession {
    pub(crate) async fn initialize_stdio(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<(), McpError> {
        let id = self.next_id();
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "initialize",
            "params": {
                "protocolVersion": LEGACY_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "tether", "version": env!("CARGO_PKG_VERSION")}
            }
        });
        let response = self.initialize_response(body, id, cancel).await?;
        let version = response
            .pointer("/result/protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                crate::protocol::protocol(self.server_name(), "missing protocol version")
            });
        let version = match version {
            Ok(version) => version,
            Err(original) => return modern_stdio::fallback(self, response, original, cancel).await,
        };
        if !matches!(version, LEGACY_VERSION | FALLBACK_VERSION) {
            return Err(crate::protocol::protocol(
                self.server_name(),
                "unsupported protocol version",
            ));
        }
        version.clone_into(&mut self.protocol_version);
        self.write_stdio(json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))
        .await
    }

    pub(crate) async fn stdio_request(
        &mut self,
        method: &str,
        params: Value,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        let id = self.next_id();
        self.stdio_round_trip(
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
            id,
            cancel,
        )
        .await
    }

    async fn stdio_round_trip(
        &mut self,
        body: Value,
        expected_id: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        let response = self
            .stdio_round_trip_raw(body, Value::from(expected_id), cancel, false)
            .await?;
        response_value(&response, self.server_name())
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded JSON-RPC receive loop handles interleaved messages"
    )]
    pub(crate) async fn stdio_round_trip_raw(
        &mut self,
        body: Value,
        expected_id: Value,
        cancel: &CancellationToken,
        modern_cancel: bool,
    ) -> Result<Value, McpError> {
        self.write_stdio(body).await?;
        loop {
            if cancel.is_cancelled() {
                return Err(self.cancelled_stdio(&expected_id, modern_cancel).await);
            }
            let line = match self.read_stdio_line(cancel).await {
                Err(_error @ McpError::Cancelled { .. }) if modern_cancel => {
                    return Err(self.cancelled_stdio(&expected_id, true).await);
                }
                result => result?,
            };
            let Some(line) = line else {
                return Err(self.server_exited());
            };
            if line.len() > MAX_LINE_BYTES {
                return Err(crate::protocol::protocol(
                    self.server_name(),
                    "stdio line exceeds the one MiB limit",
                ));
            }
            let value: Value = serde_json::from_str(&line).map_err(|_| {
                crate::protocol::protocol(self.server_name(), "stdio message is not JSON")
            })?;
            if self.handle_server_message(&value).await? {
                continue;
            }
            if value.get("id") != Some(&expected_id) {
                continue;
            }
            return Ok(value);
        }
    }

    async fn initialize_response(
        &mut self,
        body: Value,
        id: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        match tokio::time::timeout(
            self.timeout,
            self.stdio_round_trip_raw(body, Value::from(id), cancel, false),
        )
        .await
        {
            Ok(response) => response,
            Err(_) => Err(McpError::Timeout {
                server: self.server_name().to_owned(),
            }),
        }
    }

    async fn cancelled_stdio(&mut self, request_id: &Value, modern_cancel: bool) -> McpError {
        if modern_cancel {
            drop(
                self.write_stdio(json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/cancelled",
                    "params": {"requestId": request_id, "reason": "cancelled"}
                }))
                .await,
            );
        }
        McpError::Cancelled {
            server: self.server_name().to_owned(),
        }
    }

    async fn read_stdio_line(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, McpError> {
        let server = self.server_name().to_owned();
        let unavailable = self.stdio_error("stdio process is unavailable");
        let child = self.stdio.as_mut().ok_or(unavailable)?;
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(McpError::Cancelled { server }),
            line = child.read_stdout_line() => line,
        };
        match result {
            Ok(None) => {
                drop(tokio::time::timeout(Duration::from_millis(200), child.wait_stderr()).await);
                Ok(None)
            }
            Ok(line) => Ok(line),
            Err(message) => Err(McpError::Stdio { server, message }),
        }
    }

    async fn handle_server_message(&mut self, value: &Value) -> Result<bool, McpError> {
        if value.get("method").is_none() {
            return Ok(false);
        }
        let Some(id) = value.get("id") else {
            return Ok(true);
        };
        let method = value
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let response = if method == "ping" {
            json!({"jsonrpc":"2.0","id":id,"result":{}})
        } else {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"method not found"}})
        };
        self.write_stdio(response).await?;
        Ok(true)
    }

    pub(crate) async fn write_stdio(&mut self, value: Value) -> Result<(), McpError> {
        let mut bytes = serde_json::to_vec(&value)
            .map_err(|_| self.stdio_error("cannot encode stdio request"))?;
        bytes.push(b'\n');
        let unavailable = self.stdio_error("stdio process is unavailable");
        let result = {
            let child = self.stdio.as_mut().ok_or(unavailable)?;
            child.write_stdin(&bytes).await
        };
        if result.is_err() {
            drop(tokio::time::timeout(Duration::from_millis(200), self.wait_stderr()).await);
            return Err(self.server_exited());
        }
        Ok(())
    }

    async fn wait_stderr(&mut self) {
        if let Some(child) = self.stdio.as_mut() {
            drop(child.wait_stderr().await);
        }
    }

    pub(crate) async fn close_stdio(&mut self) -> Result<(), McpError> {
        let Some(mut child) = self.stdio.take() else {
            return Ok(());
        };
        drop(child.close_stdin().await);
        let waited = tokio::time::timeout(self.timeout, child.wait()).await;
        if matches!(waited, Ok(Ok(()))) {
            return Ok(());
        }
        child
            .kill()
            .await
            .map_err(|message| self.stdio_error(&message))
    }

    fn server_exited(&self) -> McpError {
        let mut stderr = self
            .stdio
            .as_ref()
            .map_or_else(String::new, |child| child.stderr_tail());
        if let McpServer::Stdio(config) = &self.server {
            stderr = mask_env_values(&stderr, config);
        }
        McpError::ServerExited {
            server: self.server_name().to_owned(),
            stderr,
        }
    }
}

pub(crate) fn response_value(value: &Value, server: &str) -> Result<Value, McpError> {
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("JSON-RPC error");
        return Ok(json!({
            "isError": true,
            "content": [{"type":"text","text":message}]
        }));
    }
    value
        .get("result")
        .cloned()
        .ok_or_else(|| crate::protocol::protocol(server, "JSON-RPC response has no result"))
}

/// Replaces every configured env value in `text`, so a server that echoes its
/// token to stderr does not put it into an error message.
fn mask_env_values(text: &str, config: &crate::stdio::StdioServerConfig) -> String {
    let mut masked = text.to_owned();
    for (_, secret) in &config.env {
        if let Ok(value) = secret.expose_text()
            && value.len() >= 4
        {
            masked = masked.replace(value, "<secret>");
        }
    }
    masked
}
