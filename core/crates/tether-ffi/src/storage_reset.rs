//! Full app data reset for the storage screen.

use std::fs;
use std::io;
use std::path::Path;

use super::storage::{StorageError, StorageRuntime, map_io, valid_storage_path};
use super::storage_delete::remove_tree;
use super::storage_machine::RemoveReportView;
use super::storage_views::directory_size;

#[uniffi::export]
impl StorageRuntime {
    /// Removes private files and database sidecars while preserving external project folders.
    ///
    /// Kotlin must clear Android caches and Keystore entries, then exit the app. All methods
    /// block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `InvalidPath` for a relative path or filesystem root.
    pub fn reset_all_data(&self) -> Result<RemoveReportView, StorageError> {
        if !valid_storage_path(&self.files_root) || !valid_storage_path(&self.database_path) {
            return Err(StorageError::InvalidPath);
        }
        let root = match fs::symlink_metadata(&self.files_root) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return remove_database_files(&self.database_path);
            }
            Err(error) => return Err(map_io(error)),
        };
        if root.file_type().is_symlink() || !root.is_dir() {
            return Err(StorageError::InvalidPath);
        }
        let mut report = RemoveReportView {
            bytes_freed: 0,
            paths_removed: 0,
        };
        for entry in fs::read_dir(&self.files_root).map_err(map_io)? {
            let path = entry.map_err(map_io)?.path();
            add_removed(&mut report, &path)?;
        }
        let database = remove_database_files(&self.database_path)?;
        report.bytes_freed = report.bytes_freed.saturating_add(database.bytes_freed);
        report.paths_removed = report.paths_removed.saturating_add(database.paths_removed);
        Ok(report)
    }
}

fn remove_database_files(path: &Path) -> Result<RemoveReportView, StorageError> {
    let mut report = RemoveReportView {
        bytes_freed: 0,
        paths_removed: 0,
    };
    add_removed(&mut report, path)?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = path.with_file_name(format!(
            "{}{}",
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default(),
            suffix
        ));
        add_removed(&mut report, &sidecar)?;
    }
    Ok(report)
}

fn add_removed(report: &mut RemoveReportView, path: &Path) -> Result<(), StorageError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(map_io(error)),
    };
    let bytes = if metadata.file_type().is_symlink() {
        0
    } else if !metadata.is_dir() {
        metadata.len()
    } else {
        directory_size(path).map_err(map_io)?
    };
    let paths = count_paths(path).map_err(map_io)?;
    remove_tree(path).map_err(map_io)?;
    report.bytes_freed = report.bytes_freed.saturating_add(bytes);
    report.paths_removed = report.paths_removed.saturating_add(paths);
    Ok(())
}

fn count_paths(path: &Path) -> io::Result<u64> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Ok(1);
    }
    fs::read_dir(path)?.try_fold(1_u64, |count, entry| {
        Ok(count.saturating_add(count_paths(&entry?.path())?))
    })
}
