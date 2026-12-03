//! UniFFI surface for guarded, checkpointed hunk undo.

use std::path::{Path, PathBuf};

use tether_engine::capture_checkpoint;
use tether_store::{BlobStore, Store};
use tether_types::ProjectId;
use tether_workspace::{Hunk, HunkLine, RevertError, revert_hunk};

use crate::files::FilesRuntime;

/// One line in a hunk supplied by the platform UI.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum HunkLineInput {
    /// A line shared by both file versions.
    Context { text: String },
    /// A line present in the current file.
    Added { text: String },
    /// A line that undo should restore.
    Removed { text: String },
}

/// A unified-diff hunk to undo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HunkInput {
    /// One-based old-file start line.
    pub old_start: u32,
    /// Old-file line count.
    pub old_len: u32,
    /// One-based new-file start line.
    pub new_start: u32,
    /// New-file line count.
    pub new_len: u32,
    /// Hunk lines without prefixes or line endings.
    pub lines: Vec<HunkLineInput>,
}

/// The text range affected by hunk undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FileTextRangeView {
    /// One-based first affected line.
    pub start_line: u32,
    /// One-based last affected line.
    pub end_line: u32,
}

/// A hunk undo operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum WorkspaceEditRuntimeError {
    /// The project or path is unsafe.
    #[error("invalid project path")]
    InvalidPath,
    /// The project or latest session is missing.
    #[error("project session not found")]
    NotFound,
    /// The current file does not contain the hunk's new lines.
    #[error("hunk does not match current file")]
    HunkDoesNotMatch,
    /// The hunk header and lines disagree.
    #[error("invalid hunk")]
    InvalidHunk,
    /// Local storage is unavailable.
    #[error("workspace edit is unavailable")]
    Unavailable,
}

#[uniffi::export]
impl FilesRuntime {
    /// Reverts one diff hunk and records a checkpoint for Rewind.
    ///
    /// # Errors
    /// Returns `HunkDoesNotMatch` when the file changed since the diff was made.
    pub fn undo_hunk(
        &self,
        project_id: &str,
        path: &str,
        hunk: HunkInput,
    ) -> Result<FileTextRangeView, WorkspaceEditRuntimeError> {
        let guard = self
            .project_guard(project_id)
            .map_err(|_| WorkspaceEditRuntimeError::NotFound)?;
        let relative = PathBuf::from(path);
        guard
            .resolve(&relative)
            .map_err(|_| WorkspaceEditRuntimeError::InvalidPath)?;
        let mut store = Store::open(Path::new(&self.database_path))
            .map_err(|_| WorkspaceEditRuntimeError::Unavailable)?;
        let project = ProjectId::new(project_id.to_owned());
        let session = store
            .list_sessions(&project)
            .map_err(|_| WorkspaceEditRuntimeError::Unavailable)?
            .into_iter()
            .next()
            .ok_or(WorkspaceEditRuntimeError::NotFound)?;
        let blobs = BlobStore::open(files_root(Path::new(&self.database_path)).join("blobs"))
            .map_err(|_| WorkspaceEditRuntimeError::Unavailable)?;
        capture_checkpoint(
            &mut store,
            &session.id,
            None,
            &guard,
            &blobs,
            std::slice::from_ref(&relative),
            now_ms(),
        )
        .map_err(|_| WorkspaceEditRuntimeError::Unavailable)?;
        let result = revert_hunk(guard.root(), &relative, &hunk.into())
            .map_err(|error| map_revert_error(&error))?;
        Ok(FileTextRangeView {
            start_line: result.start_line,
            end_line: result.end_line,
        })
    }
}

impl From<HunkInput> for Hunk {
    fn from(value: HunkInput) -> Self {
        Self {
            old_start: value.old_start,
            old_len: value.old_len,
            new_start: value.new_start,
            new_len: value.new_len,
            lines: value
                .lines
                .into_iter()
                .map(|line| match line {
                    HunkLineInput::Context { text } => HunkLine::Context(text),
                    HunkLineInput::Added { text } => HunkLine::Added(text),
                    HunkLineInput::Removed { text } => HunkLine::Removed(text),
                })
                .collect(),
        }
    }
}

fn map_revert_error(error: &RevertError) -> WorkspaceEditRuntimeError {
    match error {
        RevertError::InvalidPath => WorkspaceEditRuntimeError::InvalidPath,
        RevertError::InvalidHunk => WorkspaceEditRuntimeError::InvalidHunk,
        RevertError::HunkDoesNotMatch => WorkspaceEditRuntimeError::HunkDoesNotMatch,
        RevertError::Binary | RevertError::Io(_) => WorkspaceEditRuntimeError::Unavailable,
    }
}

fn files_root(database_path: &Path) -> PathBuf {
    let directory = database_path.parent().unwrap_or_else(|| Path::new("."));
    if directory.file_name().and_then(|name| name.to_str()) == Some("db") {
        directory.parent().unwrap_or(directory).to_owned()
    } else {
        directory.to_owned()
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use tether_store::{Store, project_dir};
    use tether_types::{ModelRef, PermissionMode, Provider};

    use super::*;

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    fn temp_dir() -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "tether-ffi-workspace-edit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        TempDir(path)
    }

    #[test]
    fn undo_hunk_records_a_checkpoint_before_editing() {
        let root = temp_dir();
        let database = root.0.join("tether.sqlite");
        let workspaces = root.0.join("workspaces");
        fs::create_dir(&workspaces).unwrap();
        let mut store = Store::open(&database).unwrap();
        store
            .set_new_project_root(Some(workspaces.to_str().unwrap()))
            .unwrap();
        let project = store.create_project("Demo", 1).unwrap();
        let workspace = project_dir(&workspaces, &project);
        fs::create_dir_all(&workspace).unwrap();
        fs::write(workspace.join("file.txt"), "new\n").unwrap();
        let session = store
            .create_session(
                &project.id,
                &ModelRef {
                    provider: Provider::OpenAi,
                    model_id: "gpt-5".into(),
                },
                PermissionMode::Ask,
                2,
            )
            .unwrap();
        drop(store);

        let runtime = FilesRuntime {
            database_path: database.to_string_lossy().into_owned(),
            workspaces_root: workspaces.to_string_lossy().into_owned(),
        };
        runtime
            .undo_hunk(
                project.id.as_str(),
                "file.txt",
                HunkInput {
                    old_start: 1,
                    old_len: 1,
                    new_start: 1,
                    new_len: 1,
                    lines: vec![
                        HunkLineInput::Removed { text: "old".into() },
                        HunkLineInput::Added { text: "new".into() },
                    ],
                },
            )
            .unwrap();
        assert_eq!(
            fs::read_to_string(workspace.join("file.txt")).unwrap(),
            "old\n"
        );
        let store = Store::open(&database).unwrap();
        assert_eq!(store.list_checkpoints(&session.id).unwrap().len(), 1);
    }
}
