use super::archive::extract_limits;
use super::storage::{StorageError, StorageRuntime, map_io, map_store_error};
use super::storage_archive_verify::{hash_file, map_archive_error, verify_folder_against_zip};
use super::storage_delete::{move_to_trash, remove_tree, restore_project};
use super::storage_views::{directory_size, is_inside};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tether_store::{ProjectRecord, Store, project_dir};
use tether_types::ProjectId;
use tether_workspace::archive::extract_zip;

/// The files and hash found while verifying a project archive.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ArchiveVerifyView {
    /// Number of selected project files.
    pub files: u64,
    /// Bytes in the selected project files.
    pub bytes: u64,
    /// Lowercase SHA-256 of the ZIP file.
    pub sha256: String,
    /// Top-level project entries omitted from the archive.
    pub not_archived: Vec<NotArchivedView>,
}

/// A top-level project entry omitted from an archive.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NotArchivedView {
    /// Relative top-level entry path.
    pub path: String,
    /// Bytes below the entry, or zero for a symlink.
    pub bytes: u64,
}

/// The number of bytes removed from a project folder.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct ArchiveReportView {
    /// Regular file bytes freed from the project folder.
    pub bytes_freed: u64,
}

/// The files and bytes restored from a project archive.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct RestoreArchiveReportView {
    /// Number of regular files restored.
    pub files: u64,
    /// Regular file bytes restored.
    pub bytes: u64,
}

#[uniffi::export]
impl StorageRuntime {
    /// Verifies a user-selected project archive without changing the project.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `ArchiveMismatch` for the first changed or missing file.
    pub fn verify_project_archive(
        &self,
        project_id: String,
        zip_path: String,
        include_ignored: bool,
    ) -> Result<ArchiveVerifyView, StorageError> {
        let zip_path = PathBuf::from(zip_path);
        let store = self.store()?;
        let project = load_project_by_id(&store, &ProjectId::new(project_id))?;
        let root = private_project_folder(&self.workspaces_root, &project)?;
        verify_folder_against_zip(&root, &self.files_root, &zip_path, include_ignored)
    }

    /// Moves a verified private project folder to its saved archive state.
    ///
    /// The folder is verified against the ZIP at `zip_path` right before it moves, and the
    /// saved hash and size come from that check, not from the caller.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `Busy`, `AlreadyArchived`, `ArchiveMismatch`, `InvalidPath`, or a storage error.
    #[expect(
        clippy::needless_pass_by_value,
        clippy::too_many_arguments,
        reason = "The FFI method matches the archive action contract"
    )]
    pub fn archive_project_files(
        &self,
        project_id: String,
        zip_path: String,
        zip_name: String,
        include_ignored: bool,
        now_ms: i64,
    ) -> Result<ArchiveReportView, StorageError> {
        let zip_path = PathBuf::from(zip_path);
        let id = ProjectId::new(project_id);
        let mut store = self.store()?;
        let project = load_project_by_id(&store, &id)?;
        if store
            .project_has_running_session(&id)
            .map_err(map_store_error)?
        {
            return Err(StorageError::Busy);
        }
        if project.archive.is_some() {
            return Err(StorageError::AlreadyArchived);
        }
        let folder = private_project_folder(&self.workspaces_root, &project)?;
        let verified =
            verify_folder_against_zip(&folder, &self.files_root, &zip_path, include_ignored)?;
        let zip_bytes = fs::metadata(&zip_path).map_err(map_io)?.len();
        let bytes = directory_size(&folder).map_err(map_io)?;
        let trash = move_to_trash(&folder, &self.workspaces_root, &id)?;
        if let Err(error) = fs::create_dir(&folder) {
            return Err(restore_after_archive_failure(
                &trash,
                &folder,
                map_io(error),
            ));
        }
        if let Err(error) =
            store.mark_project_archived(&id, now_ms, &zip_name, &verified.sha256, zip_bytes)
        {
            return Err(restore_after_archive_failure(
                &trash,
                &folder,
                map_store_error(error),
            ));
        }
        drop(remove_tree(&trash));
        Ok(ArchiveReportView { bytes_freed: bytes })
    }

    /// Restores a saved project archive after verifying its saved SHA-256.
    ///
    /// All methods block. Kotlin must call them off the main thread.
    ///
    /// # Errors
    /// Returns `NotArchived`, `ArchiveMismatch`, `InvalidPath`, or a storage error.
    pub fn restore_project_archive(
        &self,
        project_id: String,
        zip_path: String,
    ) -> Result<RestoreArchiveReportView, StorageError> {
        let zip_path = PathBuf::from(zip_path);
        let id = ProjectId::new(project_id);
        let store = self.store()?;
        let project = load_project_by_id(&store, &id)?;
        let archive = project.archive.as_ref().ok_or(StorageError::NotArchived)?;
        let saved_hash = archive.sha256.as_deref().ok_or(StorageError::NotArchived)?;
        if hash_file(&zip_path)? != saved_hash {
            return Err(StorageError::ArchiveMismatch {
                detail: "this is not the archive that was saved".into(),
            });
        }
        let folder = private_project_path(&self.workspaces_root, &project)?;
        let folder_present = empty_project_folder(&folder)?;
        let staging = staging_path(&self.workspaces_root, &id)?;
        if fs::symlink_metadata(&staging).is_ok() {
            return Err(StorageError::InvalidPath);
        }
        fs::create_dir(&staging).map_err(map_io)?;
        let report = match extract_zip(&zip_path, &staging, &extract_limits(), &|| false, false) {
            Ok(report) => report,
            Err(error) => {
                drop(remove_tree(&staging));
                return Err(map_archive_error(error));
            }
        };
        if folder_present {
            remove_empty_folder(&folder, &staging)?;
        }
        if let Err(error) = fs::rename(&staging, &folder) {
            drop(remove_tree(&staging));
            recreate_empty_folder(&folder, folder_present);
            return Err(map_io(error));
        }
        if let Err(error) = store.clear_project_archive(&id) {
            drop(fs::rename(&folder, &staging));
            drop(remove_tree(&staging));
            recreate_empty_folder(&folder, folder_present);
            return Err(map_store_error(error));
        }
        Ok(RestoreArchiveReportView {
            files: report.files,
            bytes: report.bytes,
        })
    }
}

fn recreate_empty_folder(path: &Path, was_present: bool) {
    if was_present {
        drop(fs::create_dir(path));
    }
}

fn load_project_by_id(store: &Store, id: &ProjectId) -> Result<ProjectRecord, StorageError> {
    store
        .load_project(id)
        .map_err(map_store_error)?
        .ok_or(StorageError::NotFound)
}

fn private_project_folder(root: &Path, project: &ProjectRecord) -> Result<PathBuf, StorageError> {
    let folder = private_project_path(root, project)?;
    let metadata = fs::symlink_metadata(&folder).map_err(map_io)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    Ok(folder)
}

fn private_project_path(root: &Path, project: &ProjectRecord) -> Result<PathBuf, StorageError> {
    let root_metadata = fs::symlink_metadata(root).map_err(map_io)?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    let folder = project_dir(root, project);
    if !is_inside(root, &folder) {
        return Err(StorageError::InvalidPath);
    }
    Ok(folder)
}

fn empty_project_folder(path: &Path) -> Result<bool, StorageError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(map_io(error)),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StorageError::InvalidPath);
    }
    if fs::read_dir(path).map_err(map_io)?.next().is_some() {
        return Err(StorageError::InvalidPath);
    }
    Ok(true)
}

fn staging_path(root: &Path, id: &ProjectId) -> Result<PathBuf, StorageError> {
    let id_path = Path::new(id.as_str());
    if id_path.components().count() != 1
        || !id_path
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
    {
        return Err(StorageError::InvalidPath);
    }
    Ok(root.join(format!(".restore-{}", id.as_str())))
}

fn remove_empty_folder(folder: &Path, staging: &Path) -> Result<(), StorageError> {
    fs::remove_dir(folder).map_err(|error| {
        drop(remove_tree(staging));
        map_io(error)
    })
}

fn restore_after_archive_failure(trash: &Path, folder: &Path, error: StorageError) -> StorageError {
    drop(remove_tree(folder));
    match restore_project(Some(trash), folder) {
        Ok(()) => error,
        Err(restore_error) => restore_error,
    }
}
