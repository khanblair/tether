//! Moves a chat into a project: copies its folder, changes the session's project, then removes
//! the chat folder and the open runner.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tether_store::{ProjectKind, ProjectRecord, StoreError, chat_move_folder_name, project_dir};
use tether_types::{ProjectId, SessionId, SessionStatus};

use super::{SessionRuntime, SessionRuntimeError, now_ms};
use crate::SessionRecordView;

/// How many numbered copy names to try before giving up.
const MAX_COPY_NAMES: u32 = 1000;

#[uniffi::export]
impl SessionRuntime {
    /// Moves an idle chat into a project. The chat folder is copied into the project as
    /// `from-chat-<id>`, then the session takes the project. Its checkpoints are removed, and a
    /// system note names the folder. The chat folder is removed only after the database change.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown session or project, `NotAChat` for a project session,
    /// `Busy` for a session that is not idle, `ProjectArchived` for an archived target,
    /// `SessionArchived` for an archived chat, or `Unavailable` when a copy or store step fails.
    pub fn move_session_to_project(
        &self,
        session_id: &str,
        project_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        let id = SessionId::new(session_id);
        let target_id = ProjectId::new(project_id);
        let mut store = self.store()?;
        let session = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let chat_folder = self
            .chat_folder_of(&store, &id)?
            .ok_or(SessionRuntimeError::NotAChat)?;
        if session.status != SessionStatus::Idle {
            return Err(SessionRuntimeError::Busy);
        }
        let target = store
            .load_project(&target_id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        if target.kind != ProjectKind::Project {
            return Err(SessionRuntimeError::NotFound);
        }
        if target.archive.is_some() {
            return Err(SessionRuntimeError::ProjectArchived);
        }
        let copy = self.copy_chat_folder(&chat_folder, &target, &id)?;
        if let Err(error) = store.move_chat_session_to_project(&id, &target_id, now_ms()) {
            discard_copy(copy.as_deref());
            return Err(map_move_error(&error));
        }
        self.forget_runner(session_id)?;
        self.project_roots
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .remove(&id);
        drop(fs::remove_dir_all(&chat_folder));
        let moved = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let mut view = Self::session_view(&moved);
        view.is_chat = Self::is_chat_session(&store, &moved)?;
        Ok(view)
    }
}

impl SessionRuntime {
    /// Copies a chat folder into a new `from-chat-<id>` folder inside the target project. A
    /// folder that is already there gets `-2`, `-3`, and so on. Returns `None` when the chat has
    /// no folder yet.
    fn copy_chat_folder(
        &self,
        chat_folder: &Path,
        target: &ProjectRecord,
        session_id: &SessionId,
    ) -> Result<Option<PathBuf>, SessionRuntimeError> {
        let metadata = match fs::symlink_metadata(chat_folder) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(SessionRuntimeError::Unavailable),
        };
        if !metadata.is_dir() {
            return Err(SessionRuntimeError::Unavailable);
        }
        let target_dir = project_dir(&self.files_root.join("workspaces"), target);
        fs::create_dir_all(&target_dir).map_err(|_| SessionRuntimeError::Unavailable)?;
        let destination = unused_copy_name(&target_dir, &chat_move_folder_name(session_id))?;
        fs::create_dir(&destination).map_err(|_| SessionRuntimeError::Unavailable)?;
        if copy_tree(chat_folder, &destination).is_err() {
            drop(fs::remove_dir_all(&destination));
            return Err(SessionRuntimeError::Unavailable);
        }
        Ok(Some(destination))
    }
}

/// Removes a copy that the database step did not keep.
fn discard_copy(copy: Option<&Path>) {
    if let Some(copy) = copy {
        drop(fs::remove_dir_all(copy));
    }
}

/// Picks a folder name in `parent` that does not exist yet.
fn unused_copy_name(parent: &Path, name: &str) -> Result<PathBuf, SessionRuntimeError> {
    let first = parent.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return Ok(first);
    }
    for number in 2..MAX_COPY_NAMES {
        let candidate = parent.join(format!("{name}-{number}"));
        if fs::symlink_metadata(&candidate).is_err() {
            return Ok(candidate);
        }
    }
    Err(SessionRuntimeError::Unavailable)
}

/// Copies regular files and folders from `from` into the existing folder `to`. Symbolic links
/// are skipped, never followed, and never copied.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let metadata = fs::symlink_metadata(&source)?;
        let destination = to.join(entry.file_name());
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            fs::create_dir(&destination)?;
            copy_tree(&source, &destination)?;
        } else if metadata.is_file() {
            fs::copy(&source, &destination)?;
        }
    }
    Ok(())
}

fn map_move_error(error: &StoreError) -> SessionRuntimeError {
    match error {
        StoreError::MissingSessionRow | StoreError::MissingProject => SessionRuntimeError::NotFound,
        StoreError::SessionBusy => SessionRuntimeError::Busy,
        StoreError::SessionNotChat => SessionRuntimeError::NotAChat,
        StoreError::SessionArchived => SessionRuntimeError::SessionArchived,
        StoreError::ProjectArchived => SessionRuntimeError::ProjectArchived,
        _ => SessionRuntimeError::Unavailable,
    }
}
