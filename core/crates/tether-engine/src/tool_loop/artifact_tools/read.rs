//! Paging and encoding for artifact bodies.

use serde_json::{Value, json};

use super::ArtifactText;
use crate::tool_loop::registry::ToolOutput;

const DEFAULT_LIMIT: usize = 65_536;
const MAX_LIMIT: usize = 65_536;

pub(super) fn validate(value: &Value) -> Result<(), String> {
    let _ = offset(value)?;
    let _ = limit(value)?;
    Ok(())
}

pub(super) fn read_json(artifact: ArtifactText, value: &Value) -> Result<ToolOutput, String> {
    let requested_offset = offset(value)?;
    let limit = limit(value)?;
    let total_bytes = artifact.text.len();
    let (real_offset, content, next_offset) = slice(&artifact.text, requested_offset, limit);
    let mut result = json!({
        "artifact_id": artifact.info.id,
        "title": artifact.info.title,
        "format": artifact.info.format,
        "version": artifact.info.version,
        "total_bytes": total_bytes,
        "offset": real_offset,
        "content": content,
        "next_offset": next_offset,
    });
    if let Some(language) = artifact.language {
        result["language"] = Value::String(language);
    }
    serde_json::to_string(&result)
        .map(|text| ToolOutput { text })
        .map_err(|_| "could not encode artifact result".to_owned())
}

/// An argument that is given. A model that sends `null` for an optional argument means "absent".
fn present<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.get(name).filter(|item| !item.is_null())
}

fn offset(value: &Value) -> Result<u64, String> {
    present(value, "offset")
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(|| "offset must be a non-negative integer".to_owned())
}

fn limit(value: &Value) -> Result<usize, String> {
    let requested = present(value, "limit")
        .map_or(Some(DEFAULT_LIMIT as u64), Value::as_u64)
        .ok_or_else(|| "limit must be an integer from 1 to 65536".to_owned())?;
    if requested == 0 {
        return Err("limit must be an integer from 1 to 65536".to_owned());
    }
    Ok(usize::try_from(requested.min(MAX_LIMIT as u64)).unwrap_or(MAX_LIMIT))
}

fn slice(text: &str, requested_offset: u64, limit: usize) -> (u64, String, Option<u64>) {
    let total_bytes = text.len();
    if requested_offset >= total_bytes as u64 {
        return (requested_offset, String::new(), None);
    }
    let mut start = usize::try_from(requested_offset).unwrap_or(total_bytes);
    while start < total_bytes && !text.is_char_boundary(start) {
        start += 1;
    }
    let requested_end = start.saturating_add(limit).min(total_bytes);
    let mut end = requested_end;
    while end > start && !text.is_char_boundary(end) {
        end -= 1;
    }
    if end == start {
        // The limit is smaller than the next character. Return that whole character so every
        // page moves the offset forward and a reader never loops on the same page.
        end = start + text[start..].chars().next().map_or(0, char::len_utf8);
    }
    let next_offset = (end < total_bytes).then_some(end as u64);
    (start as u64, text[start..end].to_owned(), next_offset)
}
