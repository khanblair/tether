//! Linux mode and runtime pack storage wrappers.

use tether_linux::{LinuxError, RootfsManager};
use tether_sandbox::{PackError, PackUsage, packs_disk_usage, prune_old_versions, remove_pack};

use super::storage::{StorageError, StorageRuntime};

/// Linux mode disk usage.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct LinuxUsageView {
    /// Bytes below the installed Alpine root.
    pub root_bytes: u64,
    /// Bytes in downloaded archives.
    pub cache_bytes: u64,
    /// Bytes in previous and partial roots.
    pub previous_bytes: u64,
    /// Bytes in other Linux storage.
    pub other_bytes: u64,
}

/// One installed runtime pack version and its size.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PackUsageView {
    /// Pack identifier.
    pub id: String,
    /// Installed version.
    pub version: String,
    /// Regular file bytes below the version folder.
    pub bytes: u64,
}

/// Result of removing Linux or runtime pack storage.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct RemoveReportView {
    /// Regular file bytes freed.
    pub bytes_freed: u64,
    /// Files, directories, and symlinks removed.
    pub paths_removed: u64,
}

#[uniffi::export]
impl StorageRuntime {
    /// Measures Linux mode storage below `files_root/linux`.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when Linux storage cannot be inspected.
    pub fn linux_usage(&self) -> Result<LinuxUsageView, StorageError> {
        RootfsManager::new(self.files_root.join("linux"))
            .disk_usage()
            .map(Into::into)
            .map_err(map_linux_error)
    }

    /// Removes downloaded Linux mode archives.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when Linux storage cannot be removed.
    pub fn linux_remove_download_cache(&self) -> Result<RemoveReportView, StorageError> {
        RootfsManager::new(self.files_root.join("linux"))
            .remove_download_cache()
            .map(Into::into)
            .map_err(map_linux_error)
    }

    /// Removes previous and partial Linux mode roots.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when Linux storage cannot be removed.
    pub fn linux_remove_previous(&self) -> Result<RemoveReportView, StorageError> {
        RootfsManager::new(self.files_root.join("linux"))
            .remove_previous_root()
            .map(Into::into)
            .map_err(map_linux_error)
    }

    /// Removes all Linux mode storage.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when Linux storage cannot be removed.
    pub fn linux_remove_all(&self) -> Result<RemoveReportView, StorageError> {
        RootfsManager::new(self.files_root.join("linux"))
            .remove_all()
            .map(Into::into)
            .map_err(map_linux_error)
    }

    /// Measures installed runtime packs below `files_root/runtimes`.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when runtime packs cannot be inspected.
    pub fn runtime_packs_usage(&self) -> Result<Vec<PackUsageView>, StorageError> {
        packs_disk_usage(&self.files_root.join("runtimes"))
            .map(|packs| packs.into_iter().map(Into::into).collect())
            .map_err(map_pack_error)
    }

    /// Removes one runtime pack or one version of it.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when the pack cannot be removed.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned pack identifiers"
    )]
    pub fn runtime_pack_remove(
        &self,
        id: String,
        version: Option<String>,
    ) -> Result<RemoveReportView, StorageError> {
        remove_pack(&self.files_root.join("runtimes"), &id, version.as_deref())
            .map(Into::into)
            .map_err(map_pack_error)
    }

    /// Removes old runtime pack versions and staging folders.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a path or I/O error when runtime packs cannot be pruned.
    pub fn runtime_packs_prune_old(&self) -> Result<RemoveReportView, StorageError> {
        prune_old_versions(&self.files_root.join("runtimes"))
            .map(Into::into)
            .map_err(map_pack_error)
    }
}

impl From<tether_linux::LinuxUsage> for LinuxUsageView {
    fn from(usage: tether_linux::LinuxUsage) -> Self {
        Self {
            root_bytes: usage.root_bytes,
            cache_bytes: usage.cache_bytes,
            previous_bytes: usage.previous_bytes,
            other_bytes: usage.other_bytes,
        }
    }
}

impl From<tether_linux::RemoveReport> for RemoveReportView {
    fn from(report: tether_linux::RemoveReport) -> Self {
        Self {
            bytes_freed: report.bytes_freed,
            paths_removed: report.paths_removed,
        }
    }
}

impl From<tether_sandbox::RemoveReport> for RemoveReportView {
    fn from(report: tether_sandbox::RemoveReport) -> Self {
        Self {
            bytes_freed: report.bytes_freed,
            paths_removed: report.paths_removed,
        }
    }
}

impl From<PackUsage> for PackUsageView {
    fn from(usage: PackUsage) -> Self {
        Self {
            id: usage.id,
            version: usage.version,
            bytes: usage.bytes,
        }
    }
}

fn map_linux_error(error: LinuxError) -> StorageError {
    match error {
        LinuxError::Path(_) => StorageError::InvalidPath,
        other => StorageError::Io {
            detail: other.to_string(),
        },
    }
}

fn map_pack_error(error: PackError) -> StorageError {
    match error {
        PackError::Path { .. } => StorageError::InvalidPath,
        other => StorageError::Io {
            detail: other.to_string(),
        },
    }
}
