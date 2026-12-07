//! Chat sessions: start a chat, list chats, and preview what a new chat starts with.

use std::path::PathBuf;

use tether_store::{ProjectKind, SessionRecord, Store};
use tether_types::{ModelRef, PermissionMode, SessionId};

use super::chat_tools::chat_folder;
use super::new_session::memory_entries;
use super::open::skill_catalog;
use super::{SessionRuntime, SessionRuntimeError, now_ms};
use crate::{NewSessionPreviewView, ProviderView, SessionRecordView};

/// Turns native web search off for a model that does not support it.
pub(super) fn settle_native_search(
    store: &Store,
    session: &mut SessionRecord,
) -> Result<(), SessionRuntimeError> {
    if !tether_engine::model_supports_native_web_search(session.provider, &session.model_id) {
        store
            .set_session_web_search(&session.id, false, now_ms())
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        session.web_search = false;
    }
    Ok(())
}

impl SessionRuntime {
    /// Marks a saved session view as a chat.
    pub(crate) fn chat_view(session: &SessionRecord) -> SessionRecordView {
        let mut view = Self::session_view(session);
        view.is_chat = true;
        view
    }

    /// Reports whether a session belongs to the hidden chat workspace.
    pub(crate) fn is_chat_session(
        store: &Store,
        session: &SessionRecord,
    ) -> Result<bool, SessionRuntimeError> {
        Ok(store
            .load_project(&session.project_id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .is_some_and(|project| project.kind == ProjectKind::Chat))
    }

    /// Returns the private folder of a chat, or `None` when the session is not a chat.
    pub(crate) fn chat_folder_of(
        &self,
        store: &Store,
        session_id: &SessionId,
    ) -> Result<Option<PathBuf>, SessionRuntimeError> {
        let Some(session) = store
            .load_session(session_id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
        else {
            return Ok(None);
        };
        let Some(project) = store
            .load_project(&session.project_id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
        else {
            return Ok(None);
        };
        if project.kind != ProjectKind::Chat {
            return Ok(None);
        }
        Ok(Some(chat_folder(
            &self.files_root.join("workspaces"),
            &project,
            &session.id,
        )))
    }
}

#[uniffi::export]
impl SessionRuntime {
    /// Starts a chat in the hidden chat workspace, with no project and in Ask mode.
    ///
    /// # Errors
    /// Returns `EmptyInput` for an empty model id, or `Unavailable` when storage fails.
    pub fn create_chat_session(
        &self,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        if model_id.trim().is_empty() {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let mut store = self.store()?;
        let mut session = store
            .create_chat_session(
                &ModelRef {
                    provider: provider.into(),
                    model_id: model_id.into(),
                },
                PermissionMode::Ask,
                now_ms(),
            )
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        settle_native_search(&store, &mut session)?;
        Ok(Self::chat_view(&session))
    }

    /// Lists the active chats by newest activity.
    ///
    /// # Errors
    /// Returns `Unavailable` when storage cannot be read.
    pub fn list_chat_sessions(&self) -> Result<Vec<SessionRecordView>, SessionRuntimeError> {
        self.store()?
            .list_chat_sessions()
            .map(|sessions| {
                sessions
                    .into_iter()
                    .map(|session| Self::chat_view(&session))
                    .collect()
            })
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Lists the archived chats by newest activity.
    ///
    /// # Errors
    /// Returns `Unavailable` when storage cannot be read.
    pub fn list_archived_chat_sessions(
        &self,
    ) -> Result<Vec<SessionRecordView>, SessionRuntimeError> {
        self.store()?
            .list_archived_chat_sessions()
            .map(|sessions| {
                sessions
                    .into_iter()
                    .map(|session| Self::chat_view(&session))
                    .collect()
            })
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Returns what a new chat shows before it starts: memory entries and skills. A chat has no
    /// instructions file and no last session.
    ///
    /// # Errors
    /// Returns `Unavailable` when a source cannot be read.
    pub fn chat_session_preview(&self) -> Result<NewSessionPreviewView, SessionRuntimeError> {
        let mut store = self.store()?;
        let workspace = store
            .chat_workspace(now_ms())
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let catalog = skill_catalog(&store, None, &self.files_root, &workspace.id)?;
        Ok(NewSessionPreviewView {
            instructions_file: None,
            instructions_lines: 0,
            memory_entries: memory_entries(&self.files_root)?,
            skills_available: u32::try_from(catalog.skills.len()).unwrap_or(u32::MAX),
            last_session_title: None,
            last_session_updated_at_ms: None,
        })
    }
}
