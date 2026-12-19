use crate::McpSession;
use crate::protocol::protocol;
use crate::session::Era;
use crate::stdio::{McpServer, StdioChild, StdioLauncher};
use crate::transport::{HttpPost, HttpReply, McpError, McpServerConfig};
use serde_json::Value;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub(crate) async fn launch_stdio(
    server: &McpServer,
    launcher: Arc<dyn StdioLauncher>,
) -> Result<Box<dyn StdioChild>, McpError> {
    let McpServer::Stdio(config) = server else {
        return Err(McpError::Stdio {
            server: "HTTP".to_owned(),
            message: "HTTP sessions do not launch stdio".to_owned(),
        });
    };
    let spec = config.launch_spec().map_err(|message| McpError::Stdio {
        server: config.name.clone(),
        message,
    })?;
    launcher
        .launch(spec)
        .await
        .map_err(|message| McpError::Stdio {
            server: config.name.clone(),
            message,
        })
}

impl McpSession {
    pub(crate) async fn post(
        &self,
        body: Value,
        session: bool,
        _cancel: &CancellationToken,
    ) -> Result<HttpReply, McpError> {
        let headers = self.request_headers(session)?;
        let body = serde_json::to_vec(&body)
            .map_err(|_| protocol(self.server_name(), "cannot encode request"))?;
        self.transport
            .as_ref()
            .ok_or_else(|| self.stdio_error("HTTP transport is unavailable"))?
            .post(HttpPost {
                url: self.http_config()?.request_url()?,
                headers,
                body,
            })
            .await
            .map_err(|error| with_server(error, self.server_name()))
    }

    pub(crate) fn request_headers(&self, session: bool) -> Result<Vec<(String, String)>, McpError> {
        let mut headers = vec![
            (
                "Accept".to_owned(),
                "application/json, text/event-stream".to_owned(),
            ),
            ("Content-Type".to_owned(), "application/json".to_owned()),
            (
                "MCP-Protocol-Version".to_owned(),
                self.protocol_version.clone(),
            ),
        ];
        if session && let Some(id) = &self.session_id {
            headers.push(("Mcp-Session-Id".to_owned(), id.clone()));
        }
        for (name, secret) in &self.http_config()?.headers {
            headers.push((
                name.clone(),
                secret
                    .expose_text()
                    .map_err(|_| McpError::InvalidConfig {
                        server: self.server_name().to_owned(),
                        message: "invalid header".to_owned(),
                    })?
                    .to_owned(),
            ));
        }
        Ok(headers)
    }

    pub(crate) fn server_name(&self) -> &str {
        match &self.server {
            McpServer::Http(config) => &config.name,
            McpServer::Stdio(config) => &config.name,
        }
    }

    pub(crate) fn http_config(&self) -> Result<&McpServerConfig, McpError> {
        match &self.server {
            McpServer::Http(config) => Ok(config),
            McpServer::Stdio(_) => Err(self.stdio_error("HTTP configuration is unavailable")),
        }
    }

    pub(crate) fn stdio_error(&self, message: &str) -> McpError {
        McpError::Stdio {
            server: self.server_name().to_owned(),
            message: message.to_owned(),
        }
    }

    pub(crate) fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(crate) async fn cancelled(&self, id: u64) -> McpError {
        if self.era == Era::Modern {
            return McpError::Cancelled {
                server: self.server_name().to_owned(),
            };
        }
        let token = tokio_util::sync::CancellationToken::new();
        drop(
            self.post(
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/cancelled",
                    "params": {"requestId": id, "reason": "cancelled"}
                }),
                true,
                &token,
            )
            .await,
        );
        McpError::Cancelled {
            server: self.server_name().to_owned(),
        }
    }
}

pub(crate) fn with_server(error: McpError, server: &str) -> McpError {
    match error {
        McpError::Network { message, .. } => McpError::Network {
            server: server.to_owned(),
            message,
        },
        other => other,
    }
}

pub(crate) fn validate_stdio(config: &crate::StdioServerConfig) -> Result<(), McpError> {
    if config.command.is_empty() || config.command.contains('\0') {
        return Err(McpError::InvalidConfig {
            server: config.name.clone(),
            message: "invalid command".to_owned(),
        });
    }
    for (name, _) in &config.env {
        let mut bytes = name.bytes();
        let valid = bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid {
            return Err(McpError::InvalidConfig {
                server: config.name.clone(),
                message: "invalid environment name".to_owned(),
            });
        }
    }
    Ok(())
}
