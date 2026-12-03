//! Argument helpers and small shared values for the Git and GitHub tools.

use serde_json::Value;

use crate::permissions::Effect;
use crate::tool_loop::PreparedCall;

use super::validation;

const DIFF_LIMIT: usize = 64 * 1024;

/// Caps a diff while retaining an explicit marker for the model.
pub(crate) fn cap_diff(mut value: String) -> String {
    if value.len() <= DIFF_LIMIT {
        return value;
    }
    let mut end = DIFF_LIMIT;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value.truncate(end);
    value.push_str("\n[diff truncated at 64 KiB]\n");
    value
}

pub(crate) fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

pub(crate) fn optional_string<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    value.get(key).map_or(Ok(None), |item| {
        item.as_str()
            .map(Some)
            .ok_or_else(|| format!("{key} must be a string"))
    })
}

pub(crate) fn optional_bool(value: &Value, key: &str, default: bool) -> Result<bool, String> {
    value.get(key).map_or(Ok(default), |item| {
        item.as_bool()
            .ok_or_else(|| format!("{key} must be a boolean"))
    })
}

pub(crate) fn optional_usize(value: &Value, key: &str, default: usize) -> Result<usize, String> {
    value.get(key).map_or(Ok(default), |item| {
        item.as_u64()
            .and_then(|number| usize::try_from(number).ok())
            .ok_or_else(|| format!("{key} must be a nonnegative integer"))
    })
}

pub(crate) fn no_repository_error() -> String {
    "this project is not a git repository; run git_init first".into()
}

pub(crate) fn require_object(name: &str, args_json: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(args_json).map_err(|_| "invalid JSON arguments")?;
    if !value.is_object() {
        return Err("tool arguments must be an object".into());
    }
    let allowed = validation::allowed_fields(name).ok_or("unknown tool")?;
    if value
        .as_object()
        .is_some_and(|object| object.keys().any(|key| !allowed.contains(&key.as_str())))
    {
        return Err("unknown tool argument".into());
    }
    Ok(value)
}

pub(crate) fn target_tool(
    name: &str,
    effect: Effect,
    target: String,
    payload: Value,
) -> PreparedCall {
    PreparedCall {
        tool: name.to_owned(),
        effect,
        target,
        executor: None,
        payload,
    }
}
