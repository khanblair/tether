//! Small path and clock helpers for the MCP runtime.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns the files root for a database path, skipping a trailing `db` folder.
pub(super) fn files_root(database_path: &str) -> PathBuf {
    let database_dir = Path::new(database_path)
        .parent()
        .unwrap_or_else(|| Path::new("."));
    if database_dir.file_name().and_then(|name| name.to_str()) == Some("db") {
        database_dir.parent().unwrap_or(database_dir).to_owned()
    } else {
        database_dir.to_owned()
    }
}

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}
