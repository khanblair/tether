use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tether_backup::BackupError;

use super::{BackupRuntimeError, RestoreMarker, RestoreState};

pub(super) fn write_marker(path: &Path, marker: &RestoreMarker) -> Result<(), BackupRuntimeError> {
    let temporary = path.with_extension("tmp");
    let state = match marker.state {
        RestoreState::Staged => "staged",
        RestoreState::Applying => "applying",
    };
    let json = serde_json::json!({
        "database_path": marker.database_path,
        "project_count": marker.project_count,
        "state": state,
    });
    fs::write(
        &temporary,
        serde_json::to_vec(&json).map_err(|_| unavailable())?,
    )
    .map_err(|error| map_io(&error))?;
    fs::rename(temporary, path).map_err(|error| map_io(&error))
}

pub(super) fn read_marker(path: &Path) -> Result<RestoreMarker, BackupRuntimeError> {
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|error| map_io(&error))?)
            .map_err(|_| BackupRuntimeError::Corrupt)?;
    let database_path = json
        .get("database_path")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or(BackupRuntimeError::Corrupt)?;
    let project_count = json
        .get("project_count")
        .and_then(serde_json::Value::as_u64)
        .ok_or(BackupRuntimeError::Corrupt)?;
    let state = match json.get("state").and_then(serde_json::Value::as_str) {
        Some("staged") => RestoreState::Staged,
        Some("applying") => RestoreState::Applying,
        _ => return Err(BackupRuntimeError::Corrupt),
    };
    Ok(RestoreMarker {
        database_path,
        project_count,
        state,
    })
}

pub(super) fn swap_entry(
    live: &Path,
    staged: &Path,
    previous: &Path,
) -> Result<(), BackupRuntimeError> {
    if live.exists() && !previous.exists() {
        if fs::symlink_metadata(live)
            .map_err(|error| map_io(&error))?
            .file_type()
            .is_symlink()
        {
            return Err(BackupRuntimeError::Corrupt);
        }
        if let Some(parent) = previous.parent() {
            fs::create_dir_all(parent).map_err(|error| map_io(&error))?;
        }
        fs::rename(live, previous).map_err(|error| map_io(&error))?;
    }
    if staged.exists() {
        if live.exists() {
            return Err(BackupRuntimeError::Busy);
        }
        if let Some(parent) = live.parent() {
            fs::create_dir_all(parent).map_err(|error| map_io(&error))?;
        }
        fs::rename(staged, live).map_err(|error| map_io(&error))?;
    }
    Ok(())
}

pub(super) fn validate_selection(selection: Option<&[String]>) -> Result<(), BackupRuntimeError> {
    if selection.is_some_and(|values| {
        values.iter().any(|id| {
            id.is_empty()
                || id
                    .bytes()
                    .any(|byte| !(byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))
                || values.iter().filter(|other| *other == id).count() > 1
        })
    }) {
        Err(BackupRuntimeError::InvalidSelection)
    } else {
        Ok(())
    }
}

pub(super) fn valid_path(path: &Path) -> bool {
    path.is_absolute() && path.components().count() > 1
}

pub(super) fn checked_path(path: &str) -> Result<PathBuf, BackupRuntimeError> {
    let path = PathBuf::from(path);
    valid_path(&path)
        .then_some(path)
        .ok_or(BackupRuntimeError::InvalidPath)
}

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|value| i64::try_from(value.as_millis()).ok())
        .unwrap_or_default()
}

pub(super) fn unavailable() -> BackupRuntimeError {
    BackupRuntimeError::Io {
        detail: "backup storage is unavailable".to_owned(),
    }
}

pub(super) fn map_io(error: &std::io::Error) -> BackupRuntimeError {
    BackupRuntimeError::Io {
        detail: error.to_string(),
    }
}

pub(super) fn remove_tree(path: &Path) {
    drop(fs::remove_dir_all(path));
}

pub(super) fn remove_tree_checked(path: &Path) -> Result<(), BackupRuntimeError> {
    fs::remove_dir_all(path).map_err(|error| map_io(&error))
}

pub(super) fn map_backup_error(error: &BackupError) -> BackupRuntimeError {
    match error {
        BackupError::WrongPassphrase => BackupRuntimeError::WrongPassphrase,
        BackupError::PassphraseRequired => BackupRuntimeError::PassphraseRequired,
        BackupError::NotABackup => BackupRuntimeError::NotABackup,
        BackupError::InvalidManifest { .. } | BackupError::Corrupt | BackupError::Truncated => {
            BackupRuntimeError::Corrupt
        }
        BackupError::Io { .. }
        | BackupError::UnsupportedFormat
        | BackupError::EmptyPassphrase
        | BackupError::Cancelled => unavailable(),
    }
}
