//! MCP initialization and tool operations.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::protocol::{protocol, read_response};
use crate::render::render_result;
use crate::session_support::{launch_stdio, validate_stdio, with_server};
use crate::stdio::{McpServer, StdioChild, StdioLauncher};
use crate::tool_parsing::{add_tools, list_params};
use crate::transport::{HttpDelete, McpError, McpServerConfig, McpTransport};

#[path = "session_types.rs"]
mod session_types;
pub use session_types::{McpTool, McpToolList, McpToolResult};

const CURRENT_VERSION: &str = "2025-06-18";
const FALLBACK_VERSION: &str = "2025-03-26";
const MAX_TOOLS: usize = 500;
const MAX_PAGES: usize = 100;

/// A stateful client session with one MCP server.
pub struct McpSession {
    pub(crate) server: McpServer,
    pub(crate) transport: Option<Arc<dyn McpTransport>>,
    pub(crate) stdio: Option<Box<dyn StdioChild>>,
    pub(crate) session_id: Option<String>,
    pub(crate) protocol_version: String,
    pub(crate) next_id: u64,
    pub(crate) timeout: Duration,
}

/// The transport implementation selected for an MCP session.
pub enum McpConnection {
    /// Streamable HTTP transport.
    Http(Arc<dyn McpTransport>),
    /// Newline-delimited stdio launcher.
    Stdio(Arc<dyn StdioLauncher>),
}

impl McpSession {
    /// Performs the MCP initialize handshake.
    ///
    /// # Errors
    /// Returns a configuration, transport, protocol, timeout, or cancellation error.
    pub async fn connect(
        config: McpServerConfig,
        transport: Arc<dyn McpTransport>,
        cancel: CancellationToken,
    ) -> Result<Self, McpError> {
        Self::connect_server(
            McpServer::Http(config),
            McpConnection::Http(transport),
            cancel,
        )
        .await
    }

    /// Connects to an MCP stdio server through an injected launcher.
    ///
    /// # Errors
    /// Returns a configuration, launch, protocol, timeout, or cancellation error.
    pub async fn connect_stdio(
        config: crate::StdioServerConfig,
        launcher: Arc<dyn StdioLauncher>,
        cancel: CancellationToken,
    ) -> Result<Self, McpError> {
        Self::connect_server(
            McpServer::Stdio(config),
            McpConnection::Stdio(launcher),
            cancel,
        )
        .await
    }

    /// Connects to either supported MCP server transport.
    ///
    /// # Errors
    /// Returns a configuration, launch, transport, protocol, timeout, or cancellation error.
    pub async fn connect_server(
        server: McpServer,
        connection: McpConnection,
        cancel: CancellationToken,
    ) -> Result<Self, McpError> {
        Self::connect_server_with_timeout(server, connection, cancel, Duration::from_secs(60)).await
    }

    pub(crate) async fn connect_server_with_timeout(
        server: McpServer,
        connection: McpConnection,
        cancel: CancellationToken,
        timeout: Duration,
    ) -> Result<Self, McpError> {
        let name = match &server {
            McpServer::Http(config) => {
                config.validate()?;
                config.name.clone()
            }
            McpServer::Stdio(config) => {
                validate_stdio(config)?;
                config.name.clone()
            }
        };
        let matching_connection = matches!(
            (&server, &connection),
            (McpServer::Http(_), McpConnection::Http(_))
                | (McpServer::Stdio(_), McpConnection::Stdio(_))
        );
        if !matching_connection {
            return Err(McpError::InvalidConfig {
                server: name,
                message: "server and connection transport do not match".to_owned(),
            });
        }
        let mut session = Self {
            server,
            transport: match &connection {
                McpConnection::Http(transport) => Some(Arc::clone(transport)),
                McpConnection::Stdio(_) => None,
            },
            stdio: None,
            session_id: None,
            protocol_version: CURRENT_VERSION.to_owned(),
            next_id: 1,
            timeout,
        };
        if let McpConnection::Stdio(launcher) = connection {
            session.stdio = Some(launch_stdio(&session.server, launcher).await?);
        }
        session.initialize(&cancel).await?;
        Ok(session)
    }

    /// Changes the timeout applied to each MCP operation.
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// Lists tools, following bounded cursor pages.
    ///
    /// # Errors
    /// Returns a transport or malformed MCP response error.
    #[expect(
        clippy::excessive_nesting,
        reason = "Cursor paging has a bounded page loop"
    )]
    pub async fn list_tools(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<McpToolList, McpError> {
        let mut page_count = 0;
        let mut cursor = None;
        let mut listing = McpToolList::default();
        while page_count < MAX_PAGES && listing.tools.len() < MAX_TOOLS {
            page_count += 1;
            let result = self
                .request("tools/list", list_params(cursor.as_ref()), cancel)
                .await?;
            let page = result
                .get("tools")
                .and_then(Value::as_array)
                .ok_or_else(|| protocol(self.server_name(), "tools/list result"))?;
            add_tools(&mut listing, page);
            let Some(next) = result.get("nextCursor").and_then(Value::as_str) else {
                break;
            };
            cursor = Some(next.to_owned());
        }
        Ok(listing)
    }

    /// Calls a tool and renders its untrusted result as text.
    ///
    /// # Errors
    /// Returns a transport, timeout, protocol, or cancellation error.
    pub async fn call_tool(
        &mut self,
        name: &str,
        args_json: &str,
        cancel: &CancellationToken,
    ) -> Result<McpToolResult, McpError> {
        let arguments: Value = serde_json::from_str(args_json)
            .map_err(|_| protocol(self.server_name(), "tool arguments are not JSON"))?;
        let result = self
            .request(
                "tools/call",
                json!({"name": name, "arguments": arguments}),
                cancel,
            )
            .await?;
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let (text, truncated) = render_result(&result);
        Ok(McpToolResult {
            text,
            is_error,
            truncated,
        })
    }

    /// Pings the MCP server and waits for its JSON-RPC response.
    ///
    /// # Errors
    /// Returns a transport, timeout, protocol, or cancellation error.
    pub async fn ping(&mut self, cancel: &CancellationToken) -> Result<(), McpError> {
        let response = self.request("ping", json!({}), cancel).await?;
        if response.get("isError").and_then(Value::as_bool) == Some(true) {
            let message = response
                .pointer("/content/0/text")
                .and_then(Value::as_str)
                .unwrap_or("JSON-RPC ping failed");
            return Err(protocol(self.server_name(), message));
        }
        Ok(())
    }

    /// Closes the session when the server supports DELETE.
    ///
    /// # Errors
    /// Returns a transport or HTTP error other than 405.
    pub async fn close(&mut self) -> Result<(), McpError> {
        if self.stdio.is_some() {
            return self.close_stdio().await;
        }
        if self.session_id.is_none() {
            return Ok(());
        }
        let headers = self.request_headers(true)?;
        let reply = self
            .transport
            .as_ref()
            .ok_or_else(|| self.stdio_error("HTTP transport is unavailable"))?
            .delete(HttpDelete {
                url: self.http_config()?.url.clone(),
                headers,
            })
            .await
            .map_err(|error| with_server(error, self.server_name()))?;
        if reply.status != 405 && !(200..300).contains(&reply.status) {
            return Err(McpError::Http {
                server: self.server_name().to_owned(),
                status: reply.status,
            });
        }
        self.session_id = None;
        Ok(())
    }

    async fn initialize(&mut self, cancel: &CancellationToken) -> Result<(), McpError> {
        if self.stdio.is_some() {
            let timeout = self.timeout;
            return tokio::time::timeout(timeout, self.initialize_stdio(cancel))
                .await
                .map_err(|_| McpError::Timeout {
                    server: self.server_name().to_owned(),
                })?;
        }
        let id = self.next_id();
        let body = json!({"jsonrpc":"2.0","id":id,"method":"initialize","params":{"protocolVersion":CURRENT_VERSION,"capabilities":{},"clientInfo":{"name":"tether","version":env!("CARGO_PKG_VERSION")}}});
        let reply = self.post(body, false, cancel).await?;
        let (response, session_id) = read_response(reply, id, self, cancel).await?;
        let version = response
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| protocol(self.server_name(), "missing protocol version"))?;
        if version != CURRENT_VERSION && version != FALLBACK_VERSION {
            return Err(protocol(self.server_name(), "unsupported protocol version"));
        }
        version.clone_into(&mut self.protocol_version);
        self.session_id = session_id;
        let reply = self
            .post(
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                true,
                cancel,
            )
            .await?;
        if !(200..300).contains(&reply.status) {
            return Err(McpError::Http {
                server: self.server_name().to_owned(),
                status: reply.status,
            });
        }
        Ok(())
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded stdio timeout maps cancellation and timeout state."
    )]
    async fn request(
        &mut self,
        method: &str,
        params: Value,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        if self.stdio.is_some() {
            let result =
                tokio::time::timeout(self.timeout, self.stdio_request(method, params, cancel))
                    .await;
            return match result {
                Ok(Err(error @ McpError::Cancelled { .. })) => {
                    self.discard_stale_stdio_line();
                    Err(error)
                }
                Ok(result) => result,
                Err(_) => {
                    self.discard_stale_stdio_line();
                    Err(McpError::Timeout {
                        server: self.server_name().to_owned(),
                    })
                }
            };
        }
        let id = self.next_id();
        let body = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        let first =
            tokio::time::timeout(self.timeout, self.request_once(body.clone(), id, cancel)).await;
        let Ok(first) = first else {
            return Err(McpError::Timeout {
                server: self.server_name().to_owned(),
            });
        };
        if matches!(first, Err(McpError::Http { status: 404, .. })) && self.session_id.is_some() {
            self.session_id = None;
            self.initialize(cancel).await?;
            let retry =
                tokio::time::timeout(self.timeout, self.request_once(body, id, cancel)).await;
            return match retry {
                Ok(result) => result,
                Err(_) => Err(McpError::Timeout {
                    server: self.server_name().to_owned(),
                }),
            };
        }
        first
    }

    async fn request_once(
        &self,
        body: Value,
        id: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        if cancel.is_cancelled() {
            return Err(self.cancelled(id).await);
        }
        let reply = tokio::select! { biased; () = cancel.cancelled() => return Err(self.cancelled(id).await), result = self.post(body, true, cancel) => result? };
        if reply.status == 404 {
            return Err(McpError::Http {
                server: self.server_name().to_owned(),
                status: 404,
            });
        }
        if !(200..300).contains(&reply.status) {
            return Err(McpError::Http {
                server: self.server_name().to_owned(),
                status: reply.status,
            });
        }
        Ok(read_response(reply, id, self, cancel).await?.0)
    }

    fn discard_stale_stdio_line(&mut self) {
        if let Some(child) = self.stdio.as_mut() {
            child.discard_partial_line();
        }
    }
}
