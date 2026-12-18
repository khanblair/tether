//! Reads the run payload and copies the tool context that the run executors need.

use serde_json::Value;

use super::RunContext;
use super::run_support::string;
use crate::tool_loop::ExecuteContext;

/// Copies the session fields that a run needs out of the tool execution context.
pub(super) fn run_context_for<'a>(
    context: &ExecuteContext<'a>,
    protect_files: bool,
) -> RunContext<'a> {
    RunContext {
        session_id: context.session_id.clone(),
        tool_call_id: context.tool_call_id.clone(),
        cancel: context.cancel.clone(),
        sink: context.sink,
        workspace: context.guard.root().to_owned(),
        protect_files,
    }
}

/// Values the run executors read from a prepared `run` payload.
pub(super) struct RunArgs<'p> {
    pub(super) command: &'p str,
    pub(super) cwd: &'p str,
    pub(super) timeout: Option<u64>,
    pub(super) background: bool,
    pub(super) git_auth: bool,
    pub(super) network_override: Option<bool>,
}

impl<'p> RunArgs<'p> {
    pub(super) fn read(payload: &'p Value) -> Result<Self, String> {
        Ok(Self {
            command: string(payload, "command")?,
            cwd: string(payload, "_cwd")?,
            timeout: payload.get("_timeout").and_then(Value::as_u64),
            background: payload
                .get("_background")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            git_auth: payload
                .get("_git_auth")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            network_override: payload.get("_network_override").and_then(Value::as_bool),
        })
    }
}
