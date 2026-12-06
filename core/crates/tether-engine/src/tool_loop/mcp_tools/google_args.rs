use std::fs;

use serde_json::{Map, Value};
use tether_connectors::{DriveKind, valid_file_id, valid_range};
use tether_secrets::Redactor;
use tether_workspace::PathGuard;

use super::super::super::path_utils::lexical_path;
use super::super::registry::PrepareContext;

pub(super) const INVALID_ARGUMENTS: &str = "invalid Google tool arguments";
pub(super) const DEFAULT_LIMIT: usize = 20;
const DEFAULT_MAX_CHARS: usize = 20_000;
const MIN_MAX_CHARS: usize = 500;
const MAX_MAX_CHARS: usize = 50_000;
const MAX_SHEET_CELLS: usize = 5_000;
const MAX_WRITE_BYTES: u64 = 5 * 1024 * 1024;

pub(super) struct ParsedGoogleCall {
    pub(super) target: String,
    pub(super) payload: Value,
}

pub(super) fn parse(
    name: &str,
    args_json: &str,
    context: &PrepareContext<'_>,
) -> Result<ParsedGoogleCall, String> {
    let mut payload = serde_json::from_str::<Value>(args_json).map_err(|_| INVALID_ARGUMENTS)?;
    let object = payload.as_object().cloned().ok_or(INVALID_ARGUMENTS)?;
    check_fields(name, &object)?;
    let target = match name {
        "drive_list" => parse_list(&object)?,
        "drive_read" => parse_read(&object)?,
        "drive_create" => parse_create(&mut payload, &object, context)?,
        "drive_update" => parse_update(&mut payload, &object, context)?,
        "sheets_read" => parse_sheet_read(&object)?,
        "sheets_write" => parse_sheet_write(&object)?,
        _ => return Err("unknown tool".into()),
    };
    Ok(ParsedGoogleCall { target, payload })
}

fn check_fields(name: &str, object: &Map<String, Value>) -> Result<(), String> {
    let allowed = match name {
        "drive_list" => &["name_filter", "limit"][..],
        "drive_read" => &["file_id", "max_chars"][..],
        "drive_create" => &["name", "kind", "content", "path"][..],
        "drive_update" => &["file_id", "content", "path"][..],
        "sheets_read" => &["file_id", "range", "max_chars"][..],
        "sheets_write" => &["file_id", "range", "rows", "append"][..],
        _ => return Err("unknown tool".into()),
    };
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(INVALID_ARGUMENTS.into());
    }
    Ok(())
}

fn parse_list(object: &Map<String, Value>) -> Result<String, String> {
    let filter = optional_string(object, "name_filter")?;
    if filter.is_some_and(|value| !in_chars(value, 1, 100) || value.chars().any(char::is_control)) {
        return Err(INVALID_ARGUMENTS.into());
    }
    let limit = optional_usize(object, "limit")?.unwrap_or(DEFAULT_LIMIT);
    if !(1..=50).contains(&limit) {
        return Err(INVALID_ARGUMENTS.into());
    }
    Ok(filter.map_or_else(
        || "google drive_list".into(),
        |value| format!("google drive_list {value}"),
    ))
}

fn parse_read(object: &Map<String, Value>) -> Result<String, String> {
    let id = file_id(object)?;
    validate_max_chars(object)?;
    Ok(format!("google drive_read {id}"))
}

fn parse_create(
    payload: &mut Value,
    object: &Map<String, Value>,
    context: &PrepareContext<'_>,
) -> Result<String, String> {
    let name = required_string(object, "name")?;
    if !in_chars(name, 1, 200) || name.chars().any(char::is_control) {
        return Err(INVALID_ARGUMENTS.into());
    }
    let kind = required_string(object, "kind")?;
    if !matches!(kind, "doc" | "sheet" | "text") {
        return Err(INVALID_ARGUMENTS.into());
    }
    source_path(payload, object, context)?;
    Ok(format!("google drive_create {kind} {name}"))
}

fn parse_update(
    payload: &mut Value,
    object: &Map<String, Value>,
    context: &PrepareContext<'_>,
) -> Result<String, String> {
    let id = file_id(object)?;
    source_path(payload, object, context)?;
    Ok(format!("google drive_update {id}"))
}

fn parse_sheet_read(object: &Map<String, Value>) -> Result<String, String> {
    let id = file_id(object)?;
    let range = required_string(object, "range")?;
    if !valid_range(range) {
        return Err(INVALID_ARGUMENTS.into());
    }
    validate_max_chars(object)?;
    Ok(format!("google sheets_read {id} {range}"))
}

fn parse_sheet_write(object: &Map<String, Value>) -> Result<String, String> {
    let id = file_id(object)?;
    let range = required_string(object, "range")?;
    if !valid_range(range) || !object.get("rows").is_some_and(Value::is_array) {
        return Err(INVALID_ARGUMENTS.into());
    }
    let rows = object
        .get("rows")
        .and_then(Value::as_array)
        .ok_or(INVALID_ARGUMENTS)?;
    let mut cells = 0usize;
    for row in rows {
        let row = row.as_array().ok_or(INVALID_ARGUMENTS)?;
        cells = cells.checked_add(row.len()).ok_or(INVALID_ARGUMENTS)?;
        if cells > MAX_SHEET_CELLS || row.iter().any(|cell| !cell.is_string()) {
            return Err(INVALID_ARGUMENTS.into());
        }
    }
    let append = optional_bool(object, "append")?.unwrap_or(false);
    Ok(if append {
        format!("google sheets_write {id} {range} append")
    } else {
        format!("google sheets_write {id} {range}")
    })
}

fn source_path(
    payload: &mut Value,
    object: &Map<String, Value>,
    context: &PrepareContext<'_>,
) -> Result<(), String> {
    let has_content = object.contains_key("content");
    let has_path = object.contains_key("path");
    if has_content == has_path {
        return Err(INVALID_ARGUMENTS.into());
    }
    if has_content {
        required_string(object, "content")?;
        return Ok(());
    }
    let raw = required_string(object, "path")?;
    let lexical = lexical_path(raw)?;
    if lexical.as_os_str().is_empty() {
        return Err(INVALID_ARGUMENTS.into());
    }
    let resolved = context
        .guard
        .resolve(&lexical)
        .map_err(|_| "path leaves the workspace".to_owned())?;
    let relative = resolved
        .strip_prefix(context.guard.root())
        .map_err(|_| "path leaves the workspace".to_owned())?;
    let relative = relative.to_string_lossy().replace('\\', "/");
    if relative.is_empty() {
        return Err(INVALID_ARGUMENTS.into());
    }
    if let Some(object) = payload.as_object_mut() {
        object.insert("path".into(), Value::String(relative));
    }
    Ok(())
}

fn file_id(object: &Map<String, Value>) -> Result<&str, String> {
    let id = required_string(object, "file_id")?;
    if !valid_file_id(id) {
        return Err(INVALID_ARGUMENTS.into());
    }
    Ok(id)
}

fn validate_max_chars(object: &Map<String, Value>) -> Result<usize, String> {
    let max_chars = optional_usize(object, "max_chars")?.unwrap_or(DEFAULT_MAX_CHARS);
    if !(MIN_MAX_CHARS..=MAX_MAX_CHARS).contains(&max_chars) {
        return Err(INVALID_ARGUMENTS.into());
    }
    Ok(max_chars)
}

fn required_string<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or(INVALID_ARGUMENTS.into())
}

fn optional_string<'a>(
    object: &'a Map<String, Value>,
    key: &str,
) -> Result<Option<&'a str>, String> {
    object.get(key).map_or(Ok(None), |value| {
        value.as_str().map(Some).ok_or(INVALID_ARGUMENTS.into())
    })
}

fn optional_usize(object: &Map<String, Value>, key: &str) -> Result<Option<usize>, String> {
    object.get(key).map_or(Ok(None), |value| {
        value
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .map(Some)
            .ok_or(INVALID_ARGUMENTS.into())
    })
}

fn optional_bool(object: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    object.get(key).map_or(Ok(None), |value| {
        value.as_bool().map(Some).ok_or(INVALID_ARGUMENTS.into())
    })
}

fn in_chars(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.chars().count())
}

pub(super) fn max_chars(value: &Value) -> usize {
    value
        .get("max_chars")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(DEFAULT_MAX_CHARS)
}

pub(super) fn string_value<'a>(
    object: &'a Map<String, Value>,
    key: &str,
) -> Result<&'a str, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or(INVALID_ARGUMENTS.into())
}

pub(super) fn drive_kind(value: &str) -> Result<DriveKind, String> {
    match value {
        "doc" => Ok(DriveKind::Doc),
        "sheet" => Ok(DriveKind::Sheet),
        "text" => Ok(DriveKind::Text),
        _ => Err(INVALID_ARGUMENTS.into()),
    }
}

pub(super) fn content_value(
    object: &Map<String, Value>,
    guard: &PathGuard,
) -> Result<String, String> {
    if let Some(content) = object.get("content").and_then(Value::as_str) {
        return Ok(content.to_owned());
    }
    let path = object
        .get("path")
        .and_then(Value::as_str)
        .ok_or(INVALID_ARGUMENTS)?;
    let resolved = guard
        .resolve(path)
        .map_err(|_| "path leaves the workspace".to_owned())?;
    let size = fs::metadata(&resolved)
        .map_err(|_| "could not read the workspace file".to_owned())?
        .len();
    if size > MAX_WRITE_BYTES {
        return Err("The workspace file is too large to send to Google.".into());
    }
    let bytes = fs::read(resolved).map_err(|_| "could not read the workspace file".to_owned())?;
    if bytes.len() as u64 > MAX_WRITE_BYTES {
        return Err("The workspace file is too large to send to Google.".into());
    }
    String::from_utf8(bytes).map_err(|_| "The workspace file is not UTF-8 text.".into())
}

pub(super) fn sheet_rows(object: &Map<String, Value>) -> Result<Vec<Vec<String>>, String> {
    let rows = object
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| INVALID_ARGUMENTS.to_owned())?;
    rows.iter().map(sheet_row).collect()
}

fn sheet_row(row: &Value) -> Result<Vec<String>, String> {
    let cells = row.as_array().ok_or_else(|| INVALID_ARGUMENTS.to_owned())?;
    cells.iter().map(sheet_cell).collect()
}

fn sheet_cell(cell: &Value) -> Result<String, String> {
    cell.as_str()
        .map(str::to_owned)
        .ok_or_else(|| INVALID_ARGUMENTS.to_owned())
}

pub(super) fn refuse_secret(redactor: &Redactor, content: &str) -> Result<(), String> {
    if redactor.redact(content) != content {
        return Err("The content looks like it holds a secret, so it was not sent.".into());
    }
    Ok(())
}
