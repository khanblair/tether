//! MCP manager operations.
use super::{
    CALL_TIMEOUT, CONFIG_CHANGED_ERROR, CallOptions, McpApproval, McpManager, McpServerDefinition,
    McpServerSnapshot, McpServerStatus, McpTool, McpTransportFactory, SIGN_IN_REQUIRED_TEXT,
    ServerState, cache_is_fresh, close_session, default_factory, default_stdio_launcher, now_ms,
    snapshot,
};
use std::sync::{Arc, RwLock};
use tether_mcp::{McpToolList, McpToolResult, StdioLauncher};
use tokio_util::sync::CancellationToken;
#[expect(
    clippy::excessive_nesting,
    reason = "MCP manager state transitions stay together for lock safety"
)]
impl McpManager {
    /// Creates a manager using Tether's HTTPS MCP transport.
    #[must_use]
    pub fn new(servers: Vec<McpServerDefinition>) -> Arc<Self> {
        Self::with_transport_factory(servers, default_factory())
    }

    /// Creates a manager with an injected transport factory.
    #[must_use]
    pub fn with_transport_factory(
        servers: Vec<McpServerDefinition>,
        factory: McpTransportFactory,
    ) -> Arc<Self> {
        Self::with_factory_and_clock(servers, factory, Arc::new(now_ms))
    }

    /// Creates a manager with injected transport and clock seams.
    #[must_use]
    pub fn with_factory_and_clock(
        servers: Vec<McpServerDefinition>,
        factory: McpTransportFactory,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Arc<Self> {
        Self::with_components(servers, factory, clock, default_stdio_launcher(), None)
    }

    /// Creates a manager with a custom stdio launcher and project workspace.
    #[must_use]
    pub fn with_stdio_launcher(
        servers: Vec<McpServerDefinition>,
        factory: McpTransportFactory,
        launcher: Arc<dyn StdioLauncher>,
        workspace: Option<std::path::PathBuf>,
    ) -> Arc<Self> {
        Self::with_components(servers, factory, Arc::new(now_ms), launcher, workspace)
    }

    fn with_components(
        servers: Vec<McpServerDefinition>,
        factory: McpTransportFactory,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
        stdio_launcher: Arc<dyn StdioLauncher>,
        workspace: Option<std::path::PathBuf>,
    ) -> Arc<Self> {
        let states = servers
            .into_iter()
            .map(|definition| {
                let status = if definition.enabled {
                    McpServerStatus::NotTried
                } else {
                    McpServerStatus::Disabled
                };
                let id = definition.id.clone();
                (
                    id,
                    Arc::new(tokio::sync::Mutex::new(ServerState {
                        definition,
                        status,
                        session: None,
                        tools: Vec::new(),
                        cached_at: None,
                        stdio_failures: 0,
                    })),
                )
            })
            .collect();
        Arc::new(Self {
            servers: RwLock::new(states),
            factory,
            clock,
            stdio_launcher,
            workspace,
        })
    }

    /// Returns a server's current status without connecting it.
    #[must_use]
    pub fn status(&self, id: &str) -> Option<McpServerStatus> {
        let slot = self.servers.read().ok()?.get(id)?.clone();
        Some(slot.try_lock().ok()?.status.clone())
    }

    /// Returns the last cached tool list without connecting a server.
    #[must_use]
    pub fn cached_tools(&self, id: &str) -> Vec<McpTool> {
        self.servers
            .read()
            .ok()
            .and_then(|servers| servers.get(id).cloned())
            .and_then(|slot| slot.try_lock().ok().map(|state| state.tools.clone()))
            .unwrap_or_default()
    }

    /// Returns cached tools paired with non-sensitive server metadata.
    #[must_use]
    pub fn cached_server_tools(&self) -> Vec<(McpServerSnapshot, McpTool)> {
        self.servers
            .read()
            .ok()
            .into_iter()
            .flat_map(|servers| servers.values().cloned().collect::<Vec<_>>())
            .filter_map(|slot| {
                let state = slot.try_lock().ok()?;
                if !state.definition.enabled {
                    return None;
                }
                let server = snapshot(&state.definition);
                Some(
                    state
                        .tools
                        .clone()
                        .into_iter()
                        .map(move |tool| (server.clone(), tool))
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect()
    }

    /// Resolves a cached namespaced tool for preparation.
    ///
    /// # Errors
    /// Returns an error when the cached tool or server is unavailable.
    pub fn lookup_tool(&self, name: &str) -> Result<(String, String, String, McpApproval), String> {
        self.cached_server_tools()
            .into_iter()
            .find_map(|(server, tool)| {
                (server.tool_enabled(&tool.name)
                    && tether_mcp::namespaced_tool_name(&server.name, &tool.name) == name)
                    .then(|| {
                        (
                            server.id.clone(),
                            server.name.clone(),
                            tool.name.clone(),
                            server.tool_approval(&tool.name),
                        )
                    })
            })
            .ok_or_else(|| "MCP tool is not available".to_owned())
    }

    /// Returns a non-sensitive server name.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown.
    pub fn server_name(&self, id: &str) -> Result<String, String> {
        let slot = self.slot(id)?;
        slot.try_lock()
            .map(|state| state.definition.name.clone())
            .map_err(|_| "MCP server is busy".to_owned())
    }

    /// Returns the exact safe command shown before a stdio server starts.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or busy.
    pub fn approval_target(&self, id: &str) -> Result<Option<String>, String> {
        let slot = self.slot(id)?;
        let state = slot
            .try_lock()
            .map_err(|_| "MCP server is busy".to_owned())?;
        let Some(config) = state.definition.stdio.as_ref() else {
            return Ok(None);
        };
        let workspace = self.workspace_display();
        Ok(Some(format!(
            "{} (workspace: {workspace})",
            config.display_command()
        )))
    }

    /// Returns a non-secret stamp for the connection shown in an approval card.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or busy.
    pub fn config_stamp(&self, id: &str) -> Result<String, String> {
        let slot = self.slot(id)?;
        let state = slot
            .try_lock()
            .map_err(|_| "MCP server is busy".to_owned())?;
        Ok(self.config_stamp_for(&state.definition))
    }

    /// Returns whether a server starts a local process.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or busy.
    pub fn is_stdio(&self, id: &str) -> Result<bool, String> {
        let slot = self.slot(id)?;
        let state = slot
            .try_lock()
            .map_err(|_| "MCP server is busy".to_owned())?;
        Ok(state.definition.stdio.is_some())
    }

    /// Refreshes a server's tools, connecting it lazily when needed.
    ///
    /// # Errors
    /// Returns a safe connection or MCP protocol error. The failure is also saved in status.
    pub async fn refresh(
        &self,
        id: &str,
        cancel: &CancellationToken,
    ) -> Result<McpToolList, String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        self.refresh_locked(&mut state, cancel).await
    }

    /// Connects, lists tools, and closes one server session.
    ///
    /// # Errors
    /// Returns the same connection or MCP protocol errors as [`Self::refresh`].
    pub async fn test(&self, id: &str, cancel: &CancellationToken) -> Result<McpToolList, String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        let listing = self.refresh_locked(&mut state, cancel).await;
        let close = close_session(&mut state).await;
        match (listing, close) {
            (Ok(listing), Ok(())) => Ok(listing),
            (Err(error), _) | (Ok(_), Err(error)) => Err(error),
        }
    }

    /// Returns cached tools or refreshes an expired list.
    ///
    /// # Errors
    /// Returns a safe connection or MCP protocol error.
    pub async fn tools(&self, id: &str, cancel: &CancellationToken) -> Result<McpToolList, String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        if cache_is_fresh(state.cached_at, (self.clock)()) {
            return Ok(McpToolList {
                tools: state.tools.clone(),
                warnings: Vec::new(),
            });
        }
        self.refresh_locked(&mut state, cancel).await
    }

    /// Calls one currently advertised tool. A stale list is refreshed before failure.
    ///
    /// # Errors
    /// Returns a validation, connection, timeout, cancellation, or MCP tool error.
    pub async fn call(
        &self,
        id: &str,
        tool_name: &str,
        args_json: &str,
        cancel: &CancellationToken,
    ) -> Result<McpToolResult, String> {
        self.call_internal(
            id,
            tool_name,
            args_json,
            CallOptions {
                expected_stamp: None,
                cancel,
            },
        )
        .await
    }

    /// Calls a tool only when its connection still matches an approval card.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::call`], or a stale approval error.
    pub(crate) async fn call_checked(
        &self,
        id: &str,
        tool_name: &str,
        args_json: &str,
        options: CallOptions<'_>,
    ) -> Result<McpToolResult, String> {
        self.call_internal(id, tool_name, args_json, options).await
    }

    async fn call_internal(
        &self,
        id: &str,
        tool_name: &str,
        args_json: &str,
        options: CallOptions<'_>,
    ) -> Result<McpToolResult, String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        if options
            .expected_stamp
            .is_some_and(|expected| self.config_stamp_for(&state.definition) != expected)
        {
            return Err(CONFIG_CHANGED_ERROR.to_owned());
        }
        if state.definition.stdio.is_some() && state.stdio_failures >= 2 {
            return Err("MCP stdio server failed twice; check its command and stderr".to_owned());
        }
        let listed = if state.session.is_some() && cache_is_fresh(state.cached_at, (self.clock)()) {
            state.tools.clone()
        } else {
            self.refresh_locked(&mut state, options.cancel)
                .await
                .map_err(safe_error_text)?
                .tools
        };
        if !listed.iter().any(|tool| tool.name == tool_name) {
            let refreshed = self.refresh_locked(&mut state, options.cancel).await?;
            if !refreshed.tools.iter().any(|tool| tool.name == tool_name) {
                return Err(format!("MCP tool no longer exists: {tool_name}"));
            }
        }
        let result = {
            let session = state.session.as_mut().ok_or("MCP session is unavailable")?;
            session.set_timeout(CALL_TIMEOUT);
            session
                .call_tool(tool_name, args_json, options.cancel)
                .await
                .map_err(|error| error.to_string())
        };
        match result {
            Ok(result) => {
                state.stdio_failures = 0;
                Ok(result)
            }
            Err(error) => Err(self.handle_call_failure(&mut state, error).await),
        }
    }

    fn workspace_display(&self) -> String {
        self.workspace.as_deref().map_or_else(
            || "/workspace".to_owned(),
            |path| path.display().to_string(),
        )
    }

    async fn handle_call_failure(&self, state: &mut ServerState, error: String) -> String {
        let auth_required = error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED);
        let text = if auth_required {
            SIGN_IN_REQUIRED_TEXT.to_owned()
        } else {
            error
        };
        drop(close_session(state).await);
        state.cached_at = None;
        state.status = if auth_required {
            McpServerStatus::NeedsSignIn
        } else {
            McpServerStatus::Failed(text.clone())
        };
        Self::stdio_failure(state, text)
    }

    fn config_stamp_for(&self, definition: &McpServerDefinition) -> String {
        let stamp = if let Some(config) = definition.stdio.as_ref() {
            serde_json::json!({
                "kind": "stdio",
                "enabled": definition.enabled,
                "secrets_missing": definition.secrets_missing,
                "command": config.command,
                "args": config.args,
                "env_names": config.env.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                "cwd": config.cwd.as_ref().map(|path| path.display().to_string()),
                "workspace": self.workspace_display(),
            })
        } else {
            serde_json::json!({
                "kind": "http",
                "enabled": definition.enabled,
                "secrets_missing": definition.secrets_missing,
                "url": definition.url,
                "bearer": definition.bearer.is_some(),
                "header_names": definition.headers.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                "url_secret_names": definition.url_secrets.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            })
        };
        stamp.to_string()
    }
}

fn safe_error_text(error: String) -> String {
    if error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED) {
        SIGN_IN_REQUIRED_TEXT.to_owned()
    } else {
        error
    }
}
