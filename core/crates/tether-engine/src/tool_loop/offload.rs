//! Keeps long tool results in the blob folder and a preview in the transcript.

use tether_store::BlobStore;
use tether_types::{CoreError, MessagePart, Role};

use super::{
    MAX_RESULT_CHARS, RESULT_HEAD_BYTES, RESULT_TAIL_BYTES, ToolLoopContext, now_ms, storage_error,
};

pub(super) fn append_tool_result(
    context: &mut ToolLoopContext<'_>,
    request: &mut tether_providers::ChatRequest,
    id: &tether_types::ToolCallId,
    is_error: bool,
    text: &str,
) -> Result<(), CoreError> {
    let (preview, result_ref) = offload_result(context.blobs, text)?;
    let tool_message = context
        .store
        .append_message(
            context.session_id,
            Role::Tool,
            &[MessagePart::ToolResult {
                tool_call_id: id.clone(),
                is_error,
                text: preview,
                result_ref,
            }],
            now_ms(),
        )
        .map_err(|_| storage_error())?;
    request.messages.push(tool_message);
    Ok(())
}

fn offload_result(blobs: &BlobStore, value: &str) -> Result<(String, Option<String>), CoreError> {
    if value.len() <= MAX_RESULT_CHARS {
        return Ok((value.to_owned(), None));
    }
    let hash = blobs.put(value.as_bytes()).map_err(|_| storage_error())?;
    let head_end = char_boundary_at_or_before(value, RESULT_HEAD_BYTES);
    let tail_start =
        char_boundary_at_or_after(value, value.len().saturating_sub(RESULT_TAIL_BYTES));
    let omitted = tail_start.saturating_sub(head_end);
    let preview = format!(
        "{}\n[{} bytes elided, full output stored: {}]\n{}",
        &value[..head_end],
        omitted,
        hash,
        &value[tail_start..]
    );
    Ok((preview, Some(hash)))
}

pub(super) fn char_boundary_at_or_before(value: &str, requested: usize) -> usize {
    let mut boundary = requested.min(value.len());
    while boundary > 0 && !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    boundary
}

fn char_boundary_at_or_after(value: &str, requested: usize) -> usize {
    let mut boundary = requested.min(value.len());
    while boundary < value.len() && !value.is_char_boundary(boundary) {
        boundary += 1;
    }
    boundary
}
