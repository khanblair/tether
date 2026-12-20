//! MCP server lifecycle: enable, disable, upsert, tool settings, removal, and shutdown.

use super::{
    McpManager, McpServerDefinition, McpServerStatus, McpToolSetting, ServerState, close_session,
};
use std::sync::Arc;
use tether_mcp::{Secret, StdioServerConfig};

#[expect(
    clippy::excessive_nesting,
    reason = "MCP manager state transitions stay together for lock safety"
)]
impl McpManager {
    /// Enables or disables a server and closes a session when disabling it.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or closing fails.
    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        state.definition.enabled = enabled;
        if !enabled {
            close_session(&mut state).await?;
            state.status = McpServerStatus::Disabled;
            state.tools.clear();
            state.cached_at = None;
            state.stdio_failures = 0;
            return Ok(());
        }
        state.status = McpServerStatus::NotTried;
        state.cached_at = None;
        state.stdio_failures = 0;
        Ok(())
    }

    /// Replaces one server definition and closes any old session.
    ///
    /// # Errors
    /// Returns an error when the manager or an old session cannot be updated.
    pub async fn upsert(&self, definition: McpServerDefinition) -> Result<(), String> {
        let id = definition.id.clone();
        let slot = {
            let mut servers = self
                .servers
                .write()
                .map_err(|_| "MCP manager is unavailable")?;
            if let Some(slot) = servers.get(&id) {
                slot.clone()
            } else {
                let status = if definition.enabled {
                    McpServerStatus::NotTried
                } else {
                    McpServerStatus::Disabled
                };
                let slot = Arc::new(tokio::sync::Mutex::new(ServerState {
                    status,
                    definition,
                    session: None,
                    tools: Vec::new(),
                    cached_at: None,
                    stdio_failures: 0,
                }));
                servers.insert(id, slot.clone());
                return Ok(());
            }
        };
        let mut state = slot.lock().await;
        if same_connection_config(&state.definition, &definition) {
            state.definition.tool_settings = definition.tool_settings;
            return Ok(());
        }
        // The new definition is already saved. A failed close of the old connection
        // (for example a revoked key) must not stop it from being installed.
        drop(close_session(&mut state).await);
        state.session = None;
        state.definition = definition;
        state.status = if state.definition.enabled {
            McpServerStatus::NotTried
        } else {
            McpServerStatus::Disabled
        };
        state.tools.clear();
        state.cached_at = None;
        state.stdio_failures = 0;
        Ok(())
    }

    /// Saves one per-tool setting in the in-memory definition.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or the manager is busy.
    pub async fn set_tool_setting(&self, id: &str, setting: McpToolSetting) -> Result<(), String> {
        let slot = self.slot(id)?;
        let mut state = slot.lock().await;
        if let Some(existing) = state
            .definition
            .tool_settings
            .iter_mut()
            .find(|existing| existing.tool_name == setting.tool_name)
        {
            *existing = setting;
        } else {
            state.definition.tool_settings.push(setting);
        }
        Ok(())
    }

    /// Closes and removes a server.
    ///
    /// # Errors
    /// Returns an error when the server id is unknown or closing fails.
    pub async fn remove(&self, id: &str) -> Result<(), String> {
        let slot = self
            .servers
            .write()
            .map_err(|_| "MCP manager is unavailable")?
            .remove(id)
            .ok_or("MCP server not found")?;
        let mut state = slot.lock().await;
        close_session(&mut state).await
    }

    /// Closes every active server session.
    ///
    /// # Errors
    /// Returns the first close failure, if any.
    pub async fn shutdown(&self) -> Result<(), String> {
        let slots: Vec<_> = self
            .servers
            .read()
            .map_err(|_| "MCP manager is unavailable")?
            .values()
            .cloned()
            .collect();
        for slot in slots {
            let mut state = slot.lock().await;
            close_session(&mut state).await?;
        }
        Ok(())
    }
}

fn same_connection_config(left: &McpServerDefinition, right: &McpServerDefinition) -> bool {
    left.id == right.id
        && left.name == right.name
        && left.url == right.url
        && left.enabled == right.enabled
        && left.secrets_missing == right.secrets_missing
        && left.bearer.is_some() == right.bearer.is_some()
        && same_secrets(&left.headers, &right.headers)
        && same_secrets(&left.url_secrets, &right.url_secrets)
        && same_stdio_config(left.stdio.as_ref(), right.stdio.as_ref())
}

fn same_secrets(left: &[(String, Secret)], right: &[(String, Secret)]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|((left_name, left_value), (right_name, right_value))| {
                left_name == right_name && left_value.expose() == right_value.expose()
            })
}

fn same_stdio_config(left: Option<&StdioServerConfig>, right: Option<&StdioServerConfig>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.name == right.name
                && left.command == right.command
                && left.args == right.args
                && left.cwd == right.cwd
                && same_secrets(&left.env, &right.env)
        }
        _ => false,
    }
}
