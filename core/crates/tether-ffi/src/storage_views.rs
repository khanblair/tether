//! Storage summaries and checkpoint blob cleanup.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use super::storage::{StorageError, StorageRuntime, map_io, map_store_error};
use tether_store::{BlobStore, ProjectRecord, ProjectStorage, PruneReport, project_dir};

/// Storage totals for one project.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProjectStorageView {
    /// Project id.
    pub project_id: String,
    /// Project display name.
    pub name: String,
    /// Bytes below the project folder.
    pub files_bytes: u64,
    /// Number of saved sessions.
    pub session_count: u64,
    /// Bytes in saved message parts.
    pub history_bytes: u64,
    /// Whether the project folder is inside private app storage.
    pub in_private_storage: bool,
    /// Name of the saved archive, when the project is archived.
    pub archived_name: Option<String>,
    /// Size of the saved archive in bytes, or zero when not archived.
    pub archived_bytes: u64,
}

/// Result of pruning unreferenced checkpoint blobs.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct PruneReportView {
    /// Number of blob files removed.
    pub files_removed: u64,
    /// Compressed bytes freed.
    pub bytes_freed: u64,
}

#[uniffi::export]
impl StorageRuntime {
    /// Returns per-project file, session, and transcript storage totals.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns an unavailable or filesystem error when the totals cannot be read.
    pub fn project_storage(&self) -> Result<Vec<ProjectStorageView>, StorageError> {
        let store = self.store()?;
        let projects = store.list_projects().map_err(map_store_error)?;
        let totals = store.project_storage().map_err(map_store_error)?;
        projects
            .iter()
            .map(|project| project_view(&self.workspaces_root, project, &totals))
            .collect()
    }

    /// Removes old unreferenced checkpoint blobs after a 15 minute grace period.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns an unavailable or filesystem error when the cleanup cannot run.
    pub fn prune_blobs(&self) -> Result<PruneReportView, StorageError> {
        let store = self.store()?;
        self.prune_blobs_with_store(&store)
    }
}

impl StorageRuntime {
    pub(crate) fn prune_blobs_with_store(
        &self,
        store: &tether_store::Store,
    ) -> Result<PruneReportView, StorageError> {
        let keep = store.referenced_blob_hashes().map_err(map_store_error)?;
        let root = self.files_root.join("blobs");
        if !exists_as_directory(&root)? {
            return Ok(PruneReportView {
                files_removed: 0,
                bytes_freed: 0,
            });
        }
        let blobs = BlobStore::open(root).map_err(map_io)?;
        let report = blobs
            .prune_unreferenced(&keep, Duration::from_secs(15 * 60))
            .map_err(map_io)?;
        Ok(report.into())
    }
}

impl From<PruneReport> for PruneReportView {
    fn from(report: PruneReport) -> Self {
        Self {
            files_removed: report.files_removed,
            bytes_freed: report.bytes_freed,
        }
    }
}

fn project_view(
    workspaces_root: &Path,
    project: &ProjectRecord,
    totals: &[ProjectStorage],
) -> Result<ProjectStorageView, StorageError> {
    let folder = project_dir(workspaces_root, project);
    let total = totals
        .iter()
        .find(|total| total.project_id == project.id)
        .ok_or(StorageError::Unavailable)?;
    Ok(ProjectStorageView {
        project_id: project.id.to_string(),
        name: project.name.clone(),
        files_bytes: directory_size(&folder).map_err(map_io)?,
        session_count: total.session_count,
        history_bytes: total.history_bytes,
        in_private_storage: is_inside(workspaces_root, &folder),
        archived_name: project.archive.as_ref().map(|archive| archive.name.clone()),
        archived_bytes: project.archive.as_ref().map_or(0, |archive| archive.bytes),
    })
}

pub(crate) fn directory_size(path: &Path) -> io::Result<u64> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_symlink() {
        return Ok(0);
    }
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    fs::read_dir(path)?.try_fold(0_u64, |size, entry| {
        Ok(size.saturating_add(directory_size(&entry?.path())?))
    })
}

fn exists_as_directory(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(StorageError::InvalidPath)
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(map_io(error)),
    }
}

pub(crate) fn is_inside(root: &Path, candidate: &Path) -> bool {
    normalized(root).is_some_and(|root| {
        normalized(candidate).is_some_and(|candidate| candidate.starts_with(root))
    })
}

fn normalized(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            Component::RootDir | Component::Prefix(_) | Component::Normal(_) => {
                result.push(component.as_os_str());
            }
        }
    }
    Some(result)
}
