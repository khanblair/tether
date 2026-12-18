//! Blocking storage operations for the platform storage screen.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use std::time::Duration;
use tether_store::{Store, StoreError};

pub(crate) const BLOB_MIN_AGE: Duration = Duration::from_secs(15 * 60);

/// A storage operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StorageError {
    /// One of the supplied paths or identifiers is invalid.
    #[error("storage path is invalid")]
    InvalidPath,
    /// The requested project or storage entry does not exist.
    #[error("storage entry not found")]
    NotFound,
    /// A project has a running session and cannot be changed.
    #[error("storage entry is busy")]
    Busy,
    /// A retention setting is not supported.
    #[error("storage setting is invalid")]
    InvalidSetting,
    /// The database or storage service is unavailable.
    #[error("storage is unavailable")]
    Unavailable,
    /// A filesystem operation failed.
    #[error("storage I/O failed: {detail}")]
    Io {
        /// Short operation detail for diagnostics.
        detail: String,
    },
    /// The archive does not match the project or the saved archive.
    #[error("project archive does not match: {detail}")]
    ArchiveMismatch {
        /// The first path or archive mismatch detail.
        detail: String,
    },
    /// The project already has an archive saved.
    #[error("project is already archived")]
    AlreadyArchived,
    /// The project has no restorable archive.
    #[error("project is not archived")]
    NotArchived,
}

/// Owns the paths used by blocking storage operations.
#[derive(uniffi::Object)]
pub struct StorageRuntime {
    pub(crate) database_path: PathBuf,
    pub(crate) files_root: PathBuf,
    pub(crate) workspaces_root: PathBuf,
}

#[uniffi::export]
impl StorageRuntime {
    /// Creates a storage runtime without opening or creating any storage.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `InvalidPath` when a path is relative or is the filesystem root.
    #[uniffi::constructor]
    pub fn new(
        database_path: &str,
        files_root: &str,
        workspaces_root: &str,
    ) -> Result<Arc<Self>, StorageError> {
        let paths = [
            Path::new(database_path),
            Path::new(files_root),
            Path::new(workspaces_root),
        ];
        if paths.iter().any(|path| !valid_storage_path(path)) {
            return Err(StorageError::InvalidPath);
        }
        Ok(Arc::new(Self {
            database_path: PathBuf::from(database_path),
            files_root: PathBuf::from(files_root),
            workspaces_root: PathBuf::from(workspaces_root),
        }))
    }
}

impl StorageRuntime {
    pub(crate) fn store(&self) -> Result<Store, StorageError> {
        Store::open(&self.database_path).map_err(|_| StorageError::Unavailable)
    }
}

pub(crate) fn valid_storage_path(path: &Path) -> bool {
    path.is_absolute() && !is_filesystem_root(path)
}

fn is_filesystem_root(path: &Path) -> bool {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            std::path::Component::RootDir
            | std::path::Component::Prefix(_)
            | std::path::Component::Normal(_) => normalized.push(component.as_os_str()),
        }
    }
    normalized.components().count() == 1
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err requires an owned store error"
)]
pub(crate) fn map_store_error(error: StoreError) -> StorageError {
    match error {
        StoreError::MissingProject => StorageError::NotFound,
        StoreError::ProjectBusy => StorageError::Busy,
        StoreError::InvalidSetting => StorageError::InvalidSetting,
        _ => StorageError::Unavailable,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err requires an owned filesystem error"
)]
pub(crate) fn map_io(error: std::io::Error) -> StorageError {
    StorageError::Io {
        detail: error.to_string(),
    }
}
