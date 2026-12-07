//! Retention settings and scheduled cleanup.

use super::storage::{StorageError, StorageRuntime, map_store_error};

const DAY_MS: i64 = 86_400_000;
const CHECKPOINT_DAYS: [u32; 5] = [0, 7, 14, 30, 90];
const HISTORY_DAYS: [u32; 4] = [0, 90, 180, 365];

/// Saved storage retention settings.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct RetentionView {
    /// Number of days to keep checkpoint files, or zero for forever.
    pub checkpoint_days: u32,
    /// Number of days to keep history, or zero for forever.
    pub history_days: u32,
}

/// Result of applying storage retention.
#[derive(Debug, Clone, Copy, Default, uniffi::Record)]
pub struct RetentionReportView {
    /// Checkpoint file rows marked as pruned.
    pub checkpoints_pruned: u64,
    /// Blob files removed by cleanup.
    pub blob_files_removed: u64,
    /// Compressed blob bytes freed by cleanup.
    pub blob_bytes_freed: u64,
    /// Old non-running sessions deleted.
    pub sessions_deleted: u64,
}

#[uniffi::export]
impl StorageRuntime {
    /// Reads checkpoint and history retention settings.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `InvalidSetting` for malformed saved settings.
    pub fn retention(&self) -> Result<RetentionView, StorageError> {
        let store = self.store()?;
        read_retention(&store)
    }

    /// Saves both retention settings without partially changing an invalid request.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `InvalidSetting` when either value is unsupported.
    pub fn set_retention(&self, view: RetentionView) -> Result<(), StorageError> {
        if !CHECKPOINT_DAYS.contains(&view.checkpoint_days)
            || !HISTORY_DAYS.contains(&view.history_days)
        {
            return Err(StorageError::InvalidSetting);
        }
        let mut store = self.store()?;
        store
            .set_checkpoint_retention_days(view.checkpoint_days)
            .map_err(map_store_error)?;
        store
            .set_history_retention_days(view.history_days)
            .map_err(map_store_error)
    }

    /// Applies enabled retention rules at the supplied Unix millisecond time.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a storage or filesystem error when cleanup cannot run.
    pub fn apply_retention(&self, now_ms: i64) -> Result<RetentionReportView, StorageError> {
        let mut store = self.store()?;
        let settings = read_retention(&store)?;
        let mut report = RetentionReportView::default();
        if settings.checkpoint_days > 0 {
            let cutoff = cutoff(now_ms, settings.checkpoint_days);
            report.checkpoints_pruned = store
                .prune_checkpoint_files_older_than(cutoff)
                .map_err(map_store_error)?;
            store
                .prune_tool_result_refs_older_than(cutoff)
                .map_err(map_store_error)?;
            add_blobs(&mut report, self.prune_blobs_with_store(&store)?);
        }
        if settings.history_days > 0 {
            report.sessions_deleted =
                self.delete_history(&mut store, now_ms, cutoff(now_ms, settings.history_days))?;
            add_blobs(&mut report, self.prune_blobs_with_store(&store)?);
        }
        Ok(report)
    }
}

impl StorageRuntime {
    /// Deletes old sessions and returns how many went. The folder of each deleted chat goes too.
    fn delete_history(
        &self,
        store: &mut tether_store::Store,
        now_ms: i64,
        cutoff: i64,
    ) -> Result<u64, StorageError> {
        let chats = store
            .chat_session_ids_older_than(cutoff)
            .map_err(map_store_error)?;
        let deleted = store
            .delete_sessions_older_than(cutoff)
            .map_err(map_store_error)?;
        if !chats.is_empty() {
            let workspace = store.chat_workspace(now_ms).map_err(map_store_error)?;
            let root = tether_store::project_dir(&self.workspaces_root, &workspace);
            remove_deleted_chat_folders(store, &root, &chats)?;
        }
        Ok(deleted)
    }
}

/// Removes the folder of each candidate chat that is now gone from the database. A chat that
/// survived the delete keeps its folder.
fn remove_deleted_chat_folders(
    store: &tether_store::Store,
    root: &std::path::Path,
    candidates: &[tether_types::SessionId],
) -> Result<(), StorageError> {
    for id in candidates {
        let survived = store.load_session(id).map_err(map_store_error)?.is_some();
        if !survived {
            remove_chat_folder(&root.join(id.as_str()))?;
        }
    }
    Ok(())
}

/// Removes one chat folder. A folder that is already gone is not an error.
fn remove_chat_folder(folder: &std::path::Path) -> Result<(), StorageError> {
    match std::fs::remove_dir_all(folder) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(StorageError::Io {
            detail: error.to_string(),
        }),
    }
}

fn read_retention(store: &tether_store::Store) -> Result<RetentionView, StorageError> {
    Ok(RetentionView {
        checkpoint_days: store.checkpoint_retention_days().map_err(map_store_error)?,
        history_days: store.history_retention_days().map_err(map_store_error)?,
    })
}

fn cutoff(now_ms: i64, days: u32) -> i64 {
    now_ms.saturating_sub(i64::from(days).saturating_mul(DAY_MS))
}

fn add_blobs(report: &mut RetentionReportView, blobs: super::storage_views::PruneReportView) {
    report.blob_files_removed = report
        .blob_files_removed
        .saturating_add(blobs.files_removed);
    report.blob_bytes_freed = report.blob_bytes_freed.saturating_add(blobs.bytes_freed);
}
