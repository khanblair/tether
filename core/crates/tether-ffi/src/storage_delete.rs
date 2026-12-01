//! Project deletion and recovery of interrupted private deletes.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tether_store::{ProjectRecord, Store, project_dir};
use tether_types::ProjectId;

use super::storage::{StorageError, StorageRuntime, map_io, map_store_error};
use super::storage_views::{PruneReportView, directory_size, is_inside};

static TRASH_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Fewest normal path components an external project folder may have below the filesystem root.
///
/// A user can pick a broad folder as a project root, such as the shared storage root
/// `/storage/emulated/0` (3 components). Deleting that folder in place would remove
/// everything the user keeps there, so folders this shallow are refused.
/// `/storage/emulated/0/Projects` has 4 components and is allowed.
const MIN_EXTERNAL_DEPTH: usize = 4;

/// Whether project files should be deleted with the project rows.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum DeleteFilesView {
    /// Delete the project folder.
    Delete,
    /// Keep the project folder and delete only database rows.
    Keep,
}

/// Result of deleting one project.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, uniffi::Record)]
pub struct DeleteProjectReportView {
    /// Regular file bytes freed from the project folder.
    pub files_bytes_freed: u64,
    /// Blob files removed after the project rows were deleted.
    pub blob_files_removed: u64,
    /// Compressed blob bytes freed after the project rows were deleted.
    pub blob_bytes_freed: u64,
}

#[uniffi::export]
impl StorageRuntime {
    /// Deletes a project, its rows, and optionally its files.
    ///
    /// Private folders move to a trash folder before the database transaction. External
    /// folders are removed after the rows are deleted. All methods block. Kotlin must call
    /// them off the main thread.
    ///
    /// # Errors
    /// Returns `NotFound`, `Busy`, `InvalidPath`, or a storage error.
    pub fn delete_project(
        &self,
        project_id: String,
        files: DeleteFilesView,
    ) -> Result<DeleteProjectReportView, StorageError> {
        let id = ProjectId::new(project_id);
        let mut store = self.store()?;
        let project = store
            .load_project(&id)
            .map_err(map_store_error)?
            .ok_or(StorageError::NotFound)?;
        if store
            .project_has_running_session(&id)
            .map_err(map_store_error)?
        {
            return Err(StorageError::Busy);
        }
        if matches!(files, DeleteFilesView::Keep) {
            return self.delete_rows_and_prune(&mut store, &id);
        }

        let folder = project_dir(&self.workspaces_root, &project);
        if !is_inside(&self.workspaces_root, &folder) {
            return self.delete_external(&mut store, &id, &project, &folder);
        }
        let bytes = directory_size(&folder).map_err(map_io)?;
        let trash = move_to_trash(&folder, &self.workspaces_root, &id)?;
        if let Err(error) = store.delete_project_data(&id) {
            restore_project(Some(trash.as_path()), &folder)?;
            return Err(map_store_error(error));
        }
        let blobs = self.prune_blobs_with_store(&store)?;
        drop(remove_tree(&trash));
        Ok(report(bytes, blobs))
    }

    /// Finishes private project deletes left in `.trash` by a killed process.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns a filesystem error when the trash folder cannot be inspected or removed.
    pub fn finish_pending_deletes(&self) -> Result<u32, StorageError> {
        let trash = self.workspaces_root.join(".trash");
        let metadata = match fs::symlink_metadata(&trash) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(map_io(error)),
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(StorageError::InvalidPath);
        }
        let entries = fs::read_dir(&trash).map_err(map_io)?;
        let mut removed = 0_u32;
        for entry in entries {
            let path = entry.map_err(map_io)?.path();
            remove_tree(&path).map_err(map_io)?;
            removed = removed.saturating_add(1);
        }
        Ok(removed)
    }
}

impl StorageRuntime {
    /// Deletes a project's rows, then the blobs that no other checkpoint uses.
    fn delete_rows_and_prune(
        &self,
        store: &mut Store,
        id: &ProjectId,
    ) -> Result<DeleteProjectReportView, StorageError> {
        store.delete_project_data(id).map_err(map_store_error)?;
        let blobs = self.prune_blobs_with_store(store)?;
        Ok(report(0, blobs))
    }

    /// Deletes an external project: its rows first, then its folder in place.
    ///
    /// Rows go first, so a failed database delete leaves the folder untouched. If the folder
    /// cannot be removed after its rows are gone, the files remain and the error says so.
    fn delete_external(
        &self,
        store: &mut Store,
        id: &ProjectId,
        project: &ProjectRecord,
        folder: &Path,
    ) -> Result<DeleteProjectReportView, StorageError> {
        validate_external_folder(
            folder,
            project.root.as_deref().map(Path::new),
            &self.files_root,
            &self.workspaces_root,
        )?;
        refuse_when_other_project_inside(store, &self.workspaces_root, id, folder)?;
        let bytes = directory_size(folder).map_err(map_io)?;
        store.delete_project_data(id).map_err(map_store_error)?;
        let blobs = self.prune_blobs_with_store(store)?;
        remove_tree(folder).map_err(|_| StorageError::Io {
            detail: "project removed but its folder could not be deleted".into(),
        })?;
        Ok(report(bytes, blobs))
    }
}

fn report(files_bytes_freed: u64, blobs: PruneReportView) -> DeleteProjectReportView {
    DeleteProjectReportView {
        files_bytes_freed,
        blob_files_removed: blobs.files_removed,
        blob_bytes_freed: blobs.bytes_freed,
    }
}

fn validate_external_folder(
    folder: &Path,
    selected_root: Option<&Path>,
    files_root: &Path,
    workspaces_root: &Path,
) -> Result<(), StorageError> {
    if !folder.is_absolute() || is_root(folder) {
        return Err(StorageError::InvalidPath);
    }
    let metadata = fs::symlink_metadata(folder).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            StorageError::InvalidPath
        } else {
            map_io(error)
        }
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    if selected_root.is_some_and(|root| {
        fs::symlink_metadata(root).is_ok_and(|metadata| metadata.file_type().is_symlink())
    }) {
        return Err(StorageError::InvalidPath);
    }
    let folder = fs::canonicalize(folder).map_err(map_io)?;
    if !has_enough_depth(&folder) {
        return Err(StorageError::InvalidPath);
    }
    for root in [files_root, workspaces_root] {
        let root = comparison_path(root).ok_or(StorageError::InvalidPath)?;
        if folder == root || root.starts_with(&folder) {
            return Err(StorageError::InvalidPath);
        }
    }
    Ok(())
}

/// Whether a canonical folder is deep enough to delete in place.
pub(crate) fn has_enough_depth(path: &Path) -> bool {
    path.components()
        .filter(|component| matches!(component, Component::Normal(_)))
        .count()
        >= MIN_EXTERNAL_DEPTH
}

/// Refuses to delete a folder that holds another project's folder, or is one.
///
/// Other projects whose folder is missing on disk are skipped.
fn refuse_when_other_project_inside(
    store: &Store,
    workspaces_root: &Path,
    id: &ProjectId,
    folder: &Path,
) -> Result<(), StorageError> {
    let folder = fs::canonicalize(folder).map_err(map_io)?;
    for other in store.list_projects().map_err(map_store_error)? {
        if other.id.as_str() == id.as_str() {
            continue;
        }
        let other_folder = project_dir(workspaces_root, &other);
        let Some(other_folder) = canonical_if_present(&other_folder)? else {
            continue;
        };
        if other_folder.starts_with(&folder) {
            return Err(StorageError::InvalidPath);
        }
    }
    Ok(())
}

fn canonical_if_present(path: &Path) -> Result<Option<PathBuf>, StorageError> {
    match fs::canonicalize(path) {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(map_io(error)),
    }
}

pub(crate) fn move_to_trash(
    folder: &Path,
    workspaces_root: &Path,
    project_id: &ProjectId,
) -> Result<PathBuf, StorageError> {
    let root_metadata = fs::symlink_metadata(workspaces_root).map_err(map_io)?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    let trash_root = workspaces_root.join(".trash");
    fs::create_dir_all(&trash_root).map_err(map_io)?;
    let trash_metadata = fs::symlink_metadata(&trash_root).map_err(map_io)?;
    if trash_metadata.file_type().is_symlink() || !trash_metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    for _ in 0..32 {
        let name = unique_trash_name(project_id);
        let target = trash_root.join(name);
        if target.exists() {
            continue;
        }
        fs::rename(folder, &target).map_err(map_io)?;
        return Ok(target);
    }
    Err(StorageError::Io {
        detail: "could not allocate a unique trash path".into(),
    })
}

fn unique_trash_name(project_id: &ProjectId) -> String {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let sequence = TRASH_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{}-{time}-{sequence}", project_id.as_str())
}

pub(crate) fn restore_project(trash: Option<&Path>, folder: &Path) -> Result<(), StorageError> {
    let Some(trash) = trash else {
        return Ok(());
    };
    fs::rename(trash, folder).map_err(|_| StorageError::Io {
        detail: "could not restore project after database failure".into(),
    })
}

pub(crate) fn remove_tree(path: &Path) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return fs::remove_file(path);
    }
    for entry in fs::read_dir(path)? {
        remove_tree(&entry?.path())?;
    }
    fs::remove_dir(path)
}

fn comparison_path(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let name = path.file_name()?;
    fs::canonicalize(parent)
        .ok()
        .map(|parent| parent.join(name))
}

fn is_root(path: &Path) -> bool {
    path.components().count() == 1 && path.is_absolute()
}
