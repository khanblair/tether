//! MCP initialization and tool operations.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::error::http_error;
use crate::protocol::protocol;
use crate::render::render_result;
use crate::session_support::{launch_stdio, validate_stdio, with_server};
use crate::stdio::{McpServer, StdioChild, StdioLauncher};
use crate::tool_parsing::{add_tools, list_params};
use crate::transport::{HttpDelete, McpError, McpServerConfig, McpTransport};
use crate::versions::LEGACY_VERSION;
use crate::{modern, modern_stdio, sse_session};

#[path = "session_types.rs"]
mod session_types;
pub use session_types::{McpTool, McpToolList, McpToolResult};

const MAX_TOOLS: usize = 500;
const MAX_PAGES: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Era {
    Legacy,
    Modern,
}

/// A stateful client session with one MCP server.
pub struct McpSession {
    pub(crate) server: McpServer,
    pub(crate) transport: Option<Arc<dyn McpTransport>>,
    pub(crate) stdio: Option<Box<dyn StdioChild>>,
    pub(crate) session_id: Option<String>,
    pub(crate) protocol_version: String,
    pub(crate) era: Era,
    pub(crate) from_era_cache: bool,
    pub(crate) is_sse: bool,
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
            protocol_version: LEGACY_VERSION.to_owned(),
            era: Era::Legacy,
            from_era_cache: false,
            is_sse: false,
            next_id: 1,
            timeout,
        };
        if let McpConnection::Stdio(launcher) = connection {
            let child = match tokio::time::timeout(timeout, launch_stdio(&session.server, launcher))
                .await
            {
                Ok(child) => child?,
                Err(_) => return Err(McpError::Timeout { server: name }),
            };
            session.stdio = Some(child);
        }
        sse_session::initialize_or_use_era_cache(&mut session, &cancel).await?;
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
    #[expect(
        clippy::excessive_nesting,
        reason = "Closing an SSE session handles its transport before normal HTTP cleanup."
    )]
    pub async fn close(&mut self) -> Result<(), McpError> {
        if self.stdio.is_some() {
            return self.close_stdio().await;
        }
        if self.is_sse {
            if let Some(transport) = self.transport.take() {
                transport.close();
            }
            self.is_sse = false;
            self.session_id = None;
            return Ok(());
        }
        if self.era == Era::Modern {
            return Ok(());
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
                url: self.http_config()?.request_url()?,
                headers,
            })
            .await
            .map_err(|error| with_server(error, self.server_name()))?;
        if reply.status != 405 && !(200..300).contains(&reply.status) {
            return Err(http_error(
                self.server_name(),
                reply.status,
                &reply.headers,
                self.http_config().ok(),
            ));
        }
        self.session_id = None;
        Ok(())
    }

    pub(crate) async fn initialize(&mut self, cancel: &CancellationToken) -> Result<(), McpError> {
        let result = if self.stdio.is_some() {
            tokio::time::timeout(self.timeout, self.initialize_stdio(cancel)).await
        } else {
            tokio::time::timeout(self.timeout, modern::initialize(self, cancel)).await
        };
        match result {
            Ok(result) => result,
            Err(_) => Err(self.timeout_error()),
        }
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded stdio timeout maps cancellation and timeout state."
    )]
    pub(crate) async fn request(
        &mut self,
        method: &str,
        params: Value,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        if self.stdio.is_some() {
            let result = tokio::time::timeout(
                self.timeout,
                self.stdio_request_for_era(method, params, cancel),
            )
            .await;
            return match result {
                Ok(Err(error @ McpError::Cancelled { .. })) => {
                    self.discard_stale_stdio_line();
                    Err(error)
                }
                Ok(result) => result,
                Err(_) => {
                    self.discard_stale_stdio_line();
                    Err(self.timeout_error())
                }
            };
        }
        if self.era == crate::session::Era::Modern {
            return tokio::time::timeout(
                self.timeout,
                modern::request(self, method, params, cancel),
            )
            .await
            .map_err(|_| self.timeout_error())?;
        }
        self.request_legacy(method, params, cancel).await
    }

    async fn stdio_request_for_era(
        &mut self,
        method: &str,
        params: Value,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        if self.era == Era::Modern {
            modern_stdio::request(self, method, params, cancel).await
        } else {
            self.stdio_request(method, params, cancel).await
        }
    }

    pub(crate) fn discard_stale_stdio_line(&mut self) {
        if let Some(child) = self.stdio.as_mut() {
            child.discard_partial_line();
        }
    }

    fn timeout_error(&self) -> McpError {
        McpError::Timeout {
            server: self.server_name().to_owned(),
        }
    }
}
