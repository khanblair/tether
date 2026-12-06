//! Read-only sub-agent exploration.

use serde_json::{Value, json};
use tether_providers::{BoxFuture, ChatProvider, ToolSpec};
use tether_types::CoreError;
use tokio_util::sync::CancellationToken;

use super::registry::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};
use crate::permissions::Effect;
use crate::tool_loop::{ToolLoopContext, TurnOptions};

mod execution;

#[cfg(test)]
mod tests;

pub(crate) const MAX_EXCHANGES: usize = 8;
pub(crate) const MAX_TOOL_CALLS: usize = 40;
pub(crate) const MAX_REPORT_CHARS: usize = 6_000;
pub(crate) const MAX_TASK_CHARS: usize = 2_000;
pub(crate) const WALL_CLOCK_SECONDS: u64 = 120;
const EXPLORE_TOOL: &str = "explore";

#[derive(Clone, Copy)]
pub(crate) struct ExploreLimits {
    pub(crate) max_exchanges: usize,
    pub(crate) max_tool_calls: usize,
    pub(crate) wall_clock: std::time::Duration,
}

impl Default for ExploreLimits {
    fn default() -> Self {
        Self {
            max_exchanges: MAX_EXCHANGES,
            max_tool_calls: MAX_TOOL_CALLS,
            wall_clock: std::time::Duration::from_secs(WALL_CLOCK_SECONDS),
        }
    }
}

pub(crate) struct ExploreTools;

pub(crate) struct ExploreInput<'a, 'store, 'turn> {
    pub(crate) call: PreparedCall,
    pub(crate) tool_call_id: &'a tether_types::ToolCallId,
    pub(crate) guard: &'a tether_workspace::PathGuard,
    pub(crate) provider: std::sync::Arc<dyn ChatProvider>,
    pub(crate) context: &'a mut ToolLoopContext<'store>,
    pub(crate) turn: TurnOptions<'turn>,
    pub(crate) limits: ExploreLimits,
}

impl ExploreTools {
    pub(crate) const fn new() -> Self {
        Self
    }

    pub(crate) async fn run(
        &self,
        input: ExploreInput<'_, '_, '_>,
    ) -> Result<ToolOutput, ExploreError> {
        execution::run(input).await
    }
}

impl ToolHandler for ExploreTools {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: EXPLORE_TOOL.into(),
            description: "Ask a read-only sub-agent to explore workspace files".into(),
            input_schema_json: json!({
                "type": "object",
                "properties": {
                    "task": {"type": "string", "maxLength": MAX_TASK_CHARS},
                    "paths": {"type": "array", "items": {"type": "string"}}
                },
                "required": ["task"],
                "additionalProperties": false
            })
            .to_string(),
        }]
    }

    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        if name != EXPLORE_TOOL {
            return Err("unknown tool".into());
        }
        let value: Value = serde_json::from_str(args_json).map_err(|_| "invalid JSON arguments")?;
        let object = value
            .as_object()
            .ok_or("tool arguments must be an object")?;
        if object
            .keys()
            .any(|key| !matches!(key.as_str(), "task" | "paths"))
        {
            return Err("unknown tool argument".into());
        }
        let task = value
            .get("task")
            .and_then(Value::as_str)
            .ok_or("task must be a string")?;
        if task.is_empty() || task.chars().count() > MAX_TASK_CHARS {
            return Err("task must contain 1 to 2000 characters".into());
        }
        let paths = value.get("paths").map(parse_paths).transpose()?;
        validate_paths(context, paths.as_deref())?;
        Ok(PreparedCall {
            tool: EXPLORE_TOOL.into(),
            effect: Effect::Read,
            target: paths
                .as_deref()
                .map_or_else(|| "workspace".into(), |paths| paths.join(", ")),
            executor: None,
            payload: value,
        })
    }

    fn execute<'a>(
        &'a self,
        _call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(std::future::ready(Err(
            "explore must be invoked by the tool loop".to_owned(),
        )))
    }
}

fn validate_paths(context: &PrepareContext<'_>, paths: Option<&[String]>) -> Result<(), String> {
    paths.unwrap_or_default().iter().try_for_each(|path| {
        context
            .guard
            .resolve(path)
            .map(|_| ())
            .map_err(|_| "path leaves the workspace".to_owned())
    })
}

fn parse_paths(value: &Value) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or("paths must be a list")?
        .iter()
        .map(|path| {
            path.as_str()
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| "paths must contain non-empty strings".to_owned())
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ExploreError {
    Core(CoreError),
    Limit(String),
    Cancelled,
}

impl From<CoreError> for ExploreError {
    fn from(error: CoreError) -> Self {
        if matches!(error, CoreError::Cancelled { .. }) {
            Self::Cancelled
        } else {
            Self::Core(error)
        }
    }
}

impl ExploreError {
    pub(crate) fn into_core(self) -> CoreError {
        match self {
            Self::Core(error) => error,
            Self::Cancelled => CoreError::Cancelled {
                message: "explore cancelled".into(),
            },
            Self::Limit(message) => CoreError::InvalidInput { message },
        }
    }
}

fn denied_approver() -> &'static dyn crate::Approver {
    &DenyApprover
}

struct DenyApprover;

impl crate::Approver for DenyApprover {
    fn interactive(&self) -> bool {
        false
    }

    fn decide(
        &self,
        _request: crate::ApprovalRequest,
        _cancel: CancellationToken,
    ) -> BoxFuture<'_, crate::ApprovalAnswer> {
        Box::pin(std::future::ready(crate::ApprovalAnswer::Deny {
            reason: Some("read-only exploration denies all approvals".into()),
        }))
    }
}
