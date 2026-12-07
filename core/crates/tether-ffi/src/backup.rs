//! UniFFI backup creation, inspection, staging, and restore application.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tether_backup::create::{BackupInput, BlobInput, FolderInput, NoProgress, ProjectInput};
use tether_backup::read;
use tether_store::Store;

#[path = "backup_chat.rs"]
mod backup_chat;
#[path = "backup_restore_support.rs"]
mod backup_restore_support;
#[path = "backup_support.rs"]
mod backup_support;
#[path = "backup_views.rs"]
mod backup_views;

pub use backup_views::{
    BackupOptionsView, BackupPreviewView, BackupProjectView, BackupSummaryView, RestoreOutcomeView,
    RestorePlanView,
};

use backup_chat::{extract_selection_for, live_chat_workspace};
use backup_restore_support::{
    checked_path, map_backup_error, map_io, now_ms, read_marker, remove_tree, remove_tree_checked,
    swap_entry, unavailable, valid_path, validate_selection, write_marker,
};
#[cfg(test)]
pub(super) use backup_support::ensure_supported_schema;
use backup_support::{
    backup_folders, blob_inputs, database_details, extract_projects, filter_database, inspect_at,
    project_inputs, selected_projects, snapshot_database, validate_restore_selection,
};

const STAGING_NAME: &str = "restore-staging";
const PREVIOUS_NAME: &str = "restore-previous";
const BACKUP_WORK_NAME: &str = "backup-work";
const PRIVATE_ENTRIES: [&str; 5] = ["memory", "skills", "blobs", "workspaces", "artifacts"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RestoreState {
    Staged,
    Applying,
}

#[derive(Debug, Clone)]
struct RestoreMarker {
    database_path: String,
    project_count: u64,
    state: RestoreState,
}

impl RestoreMarker {
    fn new(database: &Path, project_count: u64) -> Self {
        Self {
            database_path: database.to_string_lossy().into_owned(),
            project_count,
            state: RestoreState::Staged,
        }
    }
}

/// A backup operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BackupRuntimeError {
    #[error("backup path is invalid")]
    InvalidPath,
    #[error("backup project selection is invalid")]
    InvalidSelection,
    #[error("the input is not a Tether backup")]
    NotABackup,
    #[error("the backup passphrase is wrong")]
    WrongPassphrase,
    #[error("a passphrase is required for this backup")]
    PassphraseRequired,
    #[error("the backup is corrupt")]
    Corrupt,
    #[error("backup schema {found} is newer than supported schema {supported}")]
    UnsupportedSchema { found: u32, supported: u32 },
    #[error("a restore is already in progress")]
    Busy,
    #[error("no restore is staged")]
    NoPendingRestore,
    #[error("backup storage failed: {detail}")]
    Io { detail: String },
}

/// Owns the app data paths used by blocking backup calls.
#[derive(uniffi::Object)]
pub struct BackupRuntime {
    data_root: PathBuf,
    database_path: PathBuf,
}

#[uniffi::export]
impl BackupRuntime {
    /// Creates a backup runtime. Paths are plain local paths, not Android content URIs.
    ///
    /// Kotlin must copy SAF streams to or from a plain path before calling these blocking methods.
    ///
    /// # Errors
    /// Returns `InvalidPath` when either path is not an absolute local path.
    #[uniffi::constructor]
    pub fn new(data_root: &str, database_path: &str) -> Result<Arc<Self>, BackupRuntimeError> {
        let data_root = PathBuf::from(data_root);
        let database_path = PathBuf::from(database_path);
        if !valid_path(&data_root) || !valid_path(&database_path) {
            return Err(BackupRuntimeError::InvalidPath);
        }
        Ok(Arc::new(Self {
            data_root,
            database_path,
        }))
    }

    /// Creates and verifies a backup at a plain local destination path.
    ///
    /// # Errors
    /// Returns a typed backup error when the destination, database, project data, or passphrase is
    /// invalid.
    #[allow(clippy::needless_pass_by_value)]
    pub fn create_backup(
        &self,
        dest_path: String,
        options: BackupOptionsView,
    ) -> Result<BackupSummaryView, BackupRuntimeError> {
        let destination = checked_path(&dest_path)?;
        let work = self.new_work_dir("create")?;
        let result = self.create_at(&destination, &options, &work);
        remove_tree(&work);
        result
    }

    /// Verifies a backup and returns its metadata and missing credential references.
    ///
    /// # Errors
    /// Returns a typed backup error when the file is missing, encrypted without a passphrase, or
    /// fails verification.
    #[allow(clippy::needless_pass_by_value)]
    pub fn inspect_backup(
        &self,
        path: String,
        passphrase: Option<String>,
    ) -> Result<BackupPreviewView, BackupRuntimeError> {
        let path = checked_path(&path)?;
        let work = self.new_work_dir("inspect")?;
        let result = inspect_at(&path, &work, passphrase.as_deref());
        remove_tree(&work);
        result
    }

    /// Verifies and stages a restore without changing live data.
    ///
    /// # Errors
    /// Returns a typed backup error when verification, selection, or staging fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "The FFI method takes owned arguments from Kotlin"
    )]
    pub fn stage_restore(
        &self,
        path: String,
        passphrase: Option<String>,
        selection: Option<Vec<String>>,
    ) -> Result<RestorePlanView, BackupRuntimeError> {
        let path = checked_path(&path)?;
        validate_selection(selection.as_deref())?;
        let staging = self.data_root.join(STAGING_NAME);
        if staging.exists() {
            return Err(BackupRuntimeError::Busy);
        }
        let work = self.new_work_dir("stage")?;
        let preview = match inspect_at(&path, &work, passphrase.as_deref()) {
            Ok(preview) => preview,
            Err(error) => {
                remove_tree(&work);
                return Err(error);
            }
        };
        if let Err(error) = validate_restore_selection(&preview, selection.as_deref()) {
            remove_tree(&work);
            return Err(error);
        }
        // The chat workspace is always restored, so its folder is extracted whatever is chosen.
        let extract_selection = match extract_selection_for(&work, selection.as_deref()) {
            Ok(extract_selection) => extract_selection,
            Err(error) => {
                remove_tree(&work);
                return Err(error);
            }
        };
        fs::create_dir_all(&staging).map_err(|error| map_io(&error))?;
        let result = read::extract(
            &path,
            &work,
            passphrase.as_deref(),
            &staging,
            extract_selection.as_deref(),
        )
        .map_err(|error| map_backup_error(&error))
        .and_then(|_| {
            let staged_db = staging.join("db/tether.db");
            filter_database(&staged_db, selection.as_deref(), false)?;
            extract_projects(&staging, extract_selection.as_deref())?;
            let project_count = selection
                .clone()
                .map_or(preview.projects.len(), |values| values.len())
                as u64;
            let marker = RestoreMarker::new(&self.database_path, project_count);
            write_marker(&staging.join("marker.json"), &marker)
        });
        remove_tree(&work);
        let plan = restore_plan(&preview, selection);
        result.map(|()| plan).inspect_err(|_| {
            remove_tree(&staging);
        })
    }

    /// Cancels a staged restore and removes only its staging directory.
    ///
    /// # Errors
    /// Returns an I/O error if the staging directory cannot be removed.
    pub fn cancel_staged_restore(&self) -> Result<(), BackupRuntimeError> {
        let staging = self.data_root.join(STAGING_NAME);
        if staging.exists() {
            remove_tree_checked(&staging)?;
        }
        Ok(())
    }
}

/// Applies a pending restore before the app opens its database.
///
/// # Errors
/// Returns a typed error when the marker or staged files are corrupt or cannot be swapped.
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)]
pub fn apply_pending_restore(data_root: String) -> Result<RestoreOutcomeView, BackupRuntimeError> {
    let root = checked_path(&data_root)?;
    let staging = root.join(STAGING_NAME);
    let marker_path = staging.join("marker.json");
    if !marker_path.exists() {
        return Ok(RestoreOutcomeView {
            applied: false,
            recovered: false,
            project_count: 0,
        });
    }
    let marker = read_marker(&marker_path)?;
    let previous = root.join(PREVIOUS_NAME);
    let recovered = marker.state == RestoreState::Applying;
    if !recovered && previous.exists() {
        remove_tree_checked(&previous)?;
    }
    if !previous.exists() {
        fs::create_dir(&previous).map_err(|error| map_io(&error))?;
    }
    let mut marker = marker;
    marker.state = RestoreState::Applying;
    write_marker(&marker_path, &marker)?;
    for name in PRIVATE_ENTRIES {
        swap_entry(&root.join(name), &staging.join(name), &previous.join(name))?;
    }
    let database_stage = staging.join("db/tether.db");
    let database_previous = previous.join("database/tether.db");
    swap_entry(
        &PathBuf::from(&marker.database_path),
        &database_stage,
        &database_previous,
    )?;
    for suffix in ["-wal", "-shm"] {
        let live = PathBuf::from(format!("{}{suffix}", marker.database_path));
        let old = previous.join("database").join(format!("tether.db{suffix}"));
        swap_entry(&live, &staging.join(format!("db/tether.db{suffix}")), &old)?;
    }
    remove_tree_checked(&staging)?;
    Ok(RestoreOutcomeView {
        applied: true,
        recovered,
        project_count: marker.project_count,
    })
}

impl BackupRuntime {
    fn create_at(
        &self,
        destination: &Path,
        options: &BackupOptionsView,
        work: &Path,
    ) -> Result<BackupSummaryView, BackupRuntimeError> {
        Store::open(&self.database_path).map_err(|_| BackupRuntimeError::Io {
            detail: "database is unavailable".to_owned(),
        })?;
        let projects = selected_projects(
            &self.database_path,
            &self.data_root,
            options.project_ids.as_deref(),
        )?;
        // Chats are history, so a backup without history has no chat workspace at all.
        let chat = if options.include_history {
            live_chat_workspace(&self.database_path, &self.data_root)?
        } else {
            None
        };
        let snapshot = work.join("tether.db");
        snapshot_database(&self.database_path, &snapshot)?;
        filter_database(
            &snapshot,
            options.project_ids.as_deref(),
            !options.include_history,
        )?;
        let input = BackupInput {
            app_version: tether_engine::VERSION.to_owned(),
            schema_version: Store::open_in_memory()
                .map_err(|_| unavailable())?
                .schema_version()
                .map_err(|_| unavailable())?,
            created_at_ms: now_ms(),
            database_snapshot: snapshot,
            folders: backup_folders(&self.data_root)?,
            projects: chat_and_project_inputs(&projects, chat.as_ref(), &self.data_root, work)?,
            blobs: blob_inputs(&self.data_root)?,
        };
        let report = tether_backup::create::create(
            &input,
            work,
            destination,
            options.passphrase.as_deref(),
            &NoProgress,
        )
        .map_err(|error| map_backup_error(&error))?;
        let details = database_details(&input.database_snapshot)?;
        Ok(BackupSummaryView {
            bytes: report.bytes,
            files: report.files,
            encrypted: report.encrypted,
            project_count: projects.len() as u64,
            session_count: details.session_count,
            message_count: details.message_count,
        })
    }

    fn new_work_dir(&self, label: &str) -> Result<PathBuf, BackupRuntimeError> {
        let base = self.data_root.join("cache").join(BACKUP_WORK_NAME);
        fs::create_dir_all(&base).map_err(|error| map_io(&error))?;
        let path = base.join(format!("{label}-{}", now_ms()));
        fs::create_dir(&path).map_err(|error| map_io(&error))?;
        Ok(path)
    }
}

/// Builds the archive inputs for the selected projects and, when there is one, the chat workspace.
fn chat_and_project_inputs(
    projects: &[tether_store::ProjectRecord],
    chat: Option<&tether_store::ProjectRecord>,
    data_root: &Path,
    work: &Path,
) -> Result<Vec<ProjectInput>, BackupRuntimeError> {
    let mut inputs = project_inputs(projects, data_root, work)?;
    if let Some(chat) = chat {
        inputs.extend(project_inputs(std::slice::from_ref(chat), data_root, work)?);
    }
    Ok(inputs)
}

/// Builds the restore plan for the projects chosen in `selection`, or all projects when unset.
fn restore_plan(preview: &BackupPreviewView, selection: Option<Vec<String>>) -> RestorePlanView {
    RestorePlanView {
        projects: selection.map_or_else(
            || preview.projects.clone(),
            |ids| {
                preview
                    .projects
                    .iter()
                    .filter(|project| ids.iter().any(|id| id == &project.project_id))
                    .cloned()
                    .collect()
            },
        ),
        session_count: preview.session_count,
        message_count: preview.message_count,
        encrypted: preview.encrypted,
        missing_keys: preview.missing_keys.clone(),
    }
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
