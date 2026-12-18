use std::sync::Arc;
use std::time::Duration;

use tether_providers::{ChatProvider, ChatRequest};
use tether_types::CoreError;

use super::super::{LoopOptions, ToolLoop, ToolLoopContext, ToolLoopResult, storage_error};
use crate::executors::{RunOutcome, parse_run_result};

impl ToolLoop {
    /// Runs the exchanges of one turn. A turn that ends in an error leaves no tool call without
    /// a result, so the next request to the provider is still well formed.
    pub(in crate::tool_loop) async fn run_inner(
        &self,
        provider: Arc<dyn ChatProvider>,
        request: ChatRequest,
        context: &mut ToolLoopContext<'_>,
        options: LoopOptions<'_>,
    ) -> Result<ToolLoopResult, CoreError> {
        let result = self
            .run_exchanges(provider, request, &mut *context, options)
            .await;
        if let Err(error) = &result {
            repair_failed_calls(context, error)?;
        }
        result
    }
}

fn repair_failed_calls(
    context: &mut ToolLoopContext<'_>,
    error: &CoreError,
) -> Result<(), CoreError> {
    let text = if matches!(error, CoreError::Cancelled { .. }) {
        "This call did not run because the turn was cancelled."
    } else {
        "This call did not run because the turn failed."
    };
    context
        .store
        .repair_unanswered(context.session_id, text)
        .map_err(|_| storage_error())
}

pub(super) fn finished_metadata(
    tool: &str,
    text: &str,
    is_error: bool,
    duration: Duration,
) -> (Option<i32>, u64) {
    let exit_code = if tool == "run" && !is_error {
        match parse_run_result(text, false).outcome {
            RunOutcome::Exited(code) => Some(code),
            _ => None,
        }
    } else {
        None
    };
    (
        exit_code,
        u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
    )
}
