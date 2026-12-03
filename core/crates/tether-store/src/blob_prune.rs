//! Filesystem cleanup for content-addressed checkpoint blobs.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::{BlobStore, Store, StoreError};

/// The result of one blob cleanup pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PruneReport {
    /// Number of blob files removed.
    pub files_removed: u64,
    /// Compressed file bytes freed.
    pub bytes_freed: u64,
}

impl BlobStore {
    /// Removes unreferenced content-addressed blobs and empty prefix folders.
    ///
    /// Only regular files in a two-character lowercase hexadecimal prefix folder
    /// with a 64-character lowercase hexadecimal name are candidates. Other
    /// entries, including symlinks, are left untouched.
    ///
    /// A blob is written before the checkpoint rows that reference it are
    /// saved, so a cleanup that runs in between would see a live blob as
    /// unreferenced. To close that gap, a candidate whose modified time is
    /// newer than `min_age` ago is skipped, and so is one whose modified time
    /// cannot be read. `Duration::ZERO` removes every unreferenced candidate.
    ///
    /// # Errors
    /// Returns an error when the blob root cannot be read.
    pub fn prune_unreferenced(
        &self,
        keep: &HashSet<String>,
        min_age: Duration,
    ) -> io::Result<PruneReport> {
        let entries = fs::read_dir(&self.root)?;
        let sweep = Sweep {
            keep,
            min_age,
            now: SystemTime::now(),
        };
        let mut report = PruneReport::default();
        for path in entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| is_prefix_folder(path))
        {
            prune_prefix(&path, &sweep, &mut report);
        }
        Ok(report)
    }
}

impl Store {
    /// Returns hashes held by checkpoint files that still have their blobs.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read checkpoint files.
    pub fn referenced_blob_hashes(&self) -> Result<HashSet<String>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT blob_hash FROM checkpoint_files
             WHERE pruned = 0 AND blob_hash IS NOT NULL
             UNION
             SELECT json_extract(body_json, '$.result_ref')
             FROM message_parts
             WHERE kind = 'tool_result' AND json_extract(body_json, '$.result_ref') IS NOT NULL",
        )?;
        let hashes = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        Ok(hashes)
    }
}

fn is_prefix_folder(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    is_lower_hex(name, 2)
        && fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
}

/// The settings shared by every candidate in one cleanup pass.
struct Sweep<'a> {
    keep: &'a HashSet<String>,
    min_age: Duration,
    now: SystemTime,
}

fn prune_prefix(path: &Path, sweep: &Sweep<'_>, report: &mut PruneReport) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        prune_entry(&entry.path(), sweep, report);
    }
    if folder_is_empty(path) {
        let _remove_result = fs::remove_dir(path);
    }
}

fn prune_entry(path: &Path, sweep: &Sweep<'_>, report: &mut PruneReport) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    if !metadata.file_type().is_file()
        || !is_lower_hex(name, 64)
        || sweep.keep.contains(name)
        || !is_old_enough(&metadata, sweep)
    {
        return;
    }
    if fs::remove_file(path).is_ok() {
        report.files_removed += 1;
        report.bytes_freed += metadata.len();
    }
}

/// Returns whether a candidate has aged past the grace period.
///
/// An unreadable modified time counts as young. A modified time in the future
/// counts as age zero, so `Duration::ZERO` still removes it.
fn is_old_enough(metadata: &fs::Metadata, sweep: &Sweep<'_>) -> bool {
    let Ok(modified) = metadata.modified() else {
        return false;
    };
    let age = sweep.now.duration_since(modified).unwrap_or(Duration::ZERO);
    age >= sweep.min_age
}

fn folder_is_empty(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
