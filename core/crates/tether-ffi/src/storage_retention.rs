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
            let cutoff = cutoff(now_ms, settings.history_days);
            report.sessions_deleted = store
                .delete_sessions_older_than(cutoff)
                .map_err(map_store_error)?;
            add_blobs(&mut report, self.prune_blobs_with_store(&store)?);
        }
        Ok(report)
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
