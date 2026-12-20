//! MCP server sessions: slot lookup, connection, tool listing, and stdio failure tracking.

use super::{
    CALL_TIMEOUT, CONNECT_TIMEOUT, McpManager, McpServerStatus, ServerState, close_session,
    server_config, stdio_config,
};
use std::sync::Arc;
use tether_mcp::{McpConnection, McpError, McpSession, McpTool, McpToolList, OAuthTransport};
use tokio_util::sync::CancellationToken;

#[expect(
    clippy::excessive_nesting,
    reason = "MCP manager state transitions stay together for lock safety"
)]
impl McpManager {
    pub(super) fn slot(&self, id: &str) -> Result<Arc<tokio::sync::Mutex<ServerState>>, String> {
        self.servers
            .read()
            .map_err(|_| "MCP manager is unavailable")?
            .get(id)
            .cloned()
            .ok_or_else(|| "MCP server not found".to_owned())
    }

    pub(super) async fn refresh_locked(
        &self,
        state: &mut ServerState,
        cancel: &CancellationToken,
    ) -> Result<McpToolList, String> {
        state.cached_at = None;
        let tools = self.ensure_session_and_tools(state, cancel).await?;
        let listing = McpToolList {
            tools,
            warnings: Vec::new(),
        };
        state.cached_at = Some((self.clock)());
        Ok(listing)
    }

    async fn ensure_session_and_tools(
        &self,
        state: &mut ServerState,
        cancel: &CancellationToken,
    ) -> Result<Vec<McpTool>, String> {
        if state.definition.secrets_missing {
            return Err("A saved key is missing. Edit the server and enter it again.".to_owned());
        }
        if !state.definition.enabled {
            return Err("MCP server is disabled".to_owned());
        }
        if state.session.is_none() {
            let mut session = self.connect_session(state, cancel).await?;
            session.set_timeout(CALL_TIMEOUT);
            state.session = Some(session);
            state.status = McpServerStatus::Connected;
        }
        if state.cached_at.is_some() && !state.tools.is_empty() {
            return Ok(state.tools.clone());
        }
        let session = state.session.as_mut().ok_or("MCP session is unavailable")?;
        match session.list_tools(cancel).await {
            Ok(listing) => {
                state.tools.clone_from(&listing.tools);
                Ok(listing.tools)
            }
            Err(error) => {
                let text = error.to_string();
                drop(close_session(state).await);
                state.status = status_for_error(&error, text.clone());
                Err(Self::stdio_failure(state, text))
            }
        }
    }

    async fn connect_session(
        &self,
        state: &mut ServerState,
        cancel: &CancellationToken,
    ) -> Result<McpSession, String> {
        let (server, connection) = if let Some(config) = stdio_config(&state.definition) {
            (
                tether_mcp::McpServer::Stdio(config),
                McpConnection::Stdio(Arc::clone(&self.stdio_launcher)),
            )
        } else {
            let config = server_config(&state.definition);
            let transport = (self.factory)(&config).inspect_err(|error| {
                state.status = McpServerStatus::Failed(error.clone());
            })?;
            let transport = if let Some(bearer) = state.definition.bearer.as_ref() {
                let origin = tether_mcp::origin_for_url(&state.definition.url)
                    .ok_or_else(|| "MCP server URL is invalid".to_owned())?;
                Arc::new(OAuthTransport::new(transport, Arc::clone(bearer), origin))
                    as Arc<dyn tether_mcp::McpTransport>
            } else {
                transport
            };
            (
                tether_mcp::McpServer::Http(config),
                McpConnection::Http(transport),
            )
        };
        let connected = tokio::time::timeout(
            CONNECT_TIMEOUT,
            McpSession::connect_server(server, connection, cancel.clone()),
        )
        .await
        .map_or_else(
            |_| Err("MCP server connection timed out".to_owned()),
            |result| result.map_err(|error| error.to_string()),
        );
        connected.map_err(|error| {
            let needs_sign_in = error.starts_with("MCP server ")
                && error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED);
            state.status = if needs_sign_in {
                McpServerStatus::NeedsSignIn
            } else {
                McpServerStatus::Failed(error.clone())
            };
            Self::stdio_failure(state, error)
        })
    }

    pub(super) fn stdio_failure(state: &mut ServerState, error: String) -> String {
        if state.definition.stdio.is_none() {
            return error;
        }
        state.stdio_failures = state.stdio_failures.saturating_add(1);
        if state.stdio_failures >= 2 {
            "MCP stdio server failed twice; check its command and stderr".to_owned()
        } else {
            error
        }
    }
}

fn status_for_error(error: &McpError, text: String) -> McpServerStatus {
    if matches!(error, McpError::AuthRequired { .. }) {
        McpServerStatus::NeedsSignIn
    } else {
        McpServerStatus::Failed(text)
    }
}
