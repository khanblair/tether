//! Runs one prepared tool call and saves the exchange's cancelled calls.

use std::path::PathBuf;

use tether_types::{CoreEvent, MessagePart, Role};

use super::stream;
use super::{
    CoreError, ExecuteContext, PreparedCall, ToolExecution, ToolLoop, ToolLoopContext, now_ms,
    storage_error,
};
use crate::quality::{self, PendingChange};

pub(super) async fn execute_call(
    loop_runner: &ToolLoop,
    call: PreparedCall,
    id: &tether_types::ToolCallId,
    context: &mut ToolLoopContext<'_>,
    anchor: &tether_types::MessageId,
) -> Result<ToolExecution, String> {
    emit_tool_started(context, id);
    let session_id = context.session_id;
    let blobs = context.blobs;
    let sink = context.sink;
    let cancel = context.cancel.clone();
    let store = &mut *context.store;
    let guard = &loop_runner.guard;
    let call_tool_name = call.tool.clone();
    let mut old_texts = Vec::new();
    let mut before_edit = |paths: &[PathBuf]| {
        crate::capture_checkpoint(
            store,
            session_id,
            Some(anchor),
            guard,
            blobs,
            paths,
            now_ms(),
        )
        .map(|_| ())
        .map_err(|_| "could not save checkpoint".to_owned())?;
        old_texts.extend(
            paths
                .iter()
                .map(|path| quality::pending_change(path.clone(), quality::old_text(guard, path))),
        );
        Ok(())
    };
    let output = loop_runner
        .registry
        .execute(
            call,
            ExecuteContext {
                session_id,
                tool_call_id: id,
                cancel,
                sink,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await?;
    Ok(ToolExecution {
        text: output.text,
        changes: changes_for_tool(&call_tool_name, old_texts),
    })
}

fn emit_tool_started(context: &ToolLoopContext<'_>, id: &tether_types::ToolCallId) {
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::ToolStarted {
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
        });
    }
}

/// Keeps the prior file texts only for native file-edit tools.
fn changes_for_tool(tool: &str, old_texts: Vec<PendingChange>) -> Vec<PendingChange> {
    if is_native_file_edit(tool) {
        old_texts
    } else {
        Vec::new()
    }
}

fn is_native_file_edit(tool: &str) -> bool {
    matches!(
        tool,
        "write_file" | "edit_file" | "multi_edit" | "move_file" | "delete_file"
    )
}

pub(super) fn save_cancelled_calls(
    context: &mut ToolLoopContext<'_>,
    pending: &[stream::Call],
) -> Result<(), CoreError> {
    for call in pending {
        context
            .store
            .append_message(
                context.session_id,
                Role::Tool,
                &[MessagePart::ToolResult {
                    tool_call_id: call.id.clone(),
                    is_error: true,
                    text: "tool cancelled before execution".into(),
                    result_ref: None,
                }],
                now_ms(),
            )
            .map_err(|_| storage_error())?;
    }
    Ok(())
}
