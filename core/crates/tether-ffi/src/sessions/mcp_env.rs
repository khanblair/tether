//! Session methods for staging MCP environment values.

use super::{SessionRuntime, SessionRuntimeError};
use crate::McpEnvEntryInput;
use tether_secrets::Secret;

#[uniffi::export]
impl SessionRuntime {
    /// Stages secret environment values for one approved MCP add call.
    ///
    /// # Errors
    /// Returns `EmptyInput` when the call id, names, count, or values are invalid.
    pub fn stage_mcp_env(
        &self,
        tool_call_id: &str,
        entries: Vec<McpEnvEntryInput>,
    ) -> Result<(), SessionRuntimeError> {
        let entries = entries
            .into_iter()
            .map(|entry| (entry.name, Secret::from_text(&entry.value)))
            .collect();
        self.staged_mcp_env
            .stage(tool_call_id, entries)
            .map_err(|_| map_stage_error())
    }

    /// Drops staged MCP environment values for one tool call.
    pub fn clear_mcp_env(&self, tool_call_id: &str) {
        self.staged_mcp_env.clear(tool_call_id);
    }
}

fn map_stage_error() -> SessionRuntimeError {
    SessionRuntimeError::EmptyInput
}
