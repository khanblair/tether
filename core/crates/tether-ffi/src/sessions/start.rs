//! Session start and empty-session cleanup entry points.

use tether_store::{ProjectKind, SessionRecord, Store};
use tether_types::{ModelRef, PermissionMode, ProjectId, SessionId};

use super::{SessionRuntime, SessionRuntimeError, chat, now_ms};
use crate::{ProviderView, SessionRecordView};

fn model(provider: ProviderView, model_id: &str) -> ModelRef {
    ModelRef {
        provider: provider.into(),
        model_id: model_id.into(),
    }
}

impl SessionRuntime {
    fn open_session_ids(&self) -> Result<Vec<SessionId>, SessionRuntimeError> {
        self.runners
            .lock()
            .map(|runners| runners.keys().cloned().collect())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    fn reusable_session(
        store: &mut Store,
        project_id: &ProjectId,
        skip: &[SessionId],
        model: &ModelRef,
    ) -> Result<Option<SessionRecord>, SessionRuntimeError> {
        let Some(id) = store
            .find_empty_session(project_id, skip)
            .map_err(|_| SessionRuntimeError::Unavailable)?
        else {
            return Ok(None);
        };
        store
            .reuse_empty_session(&id, model, PermissionMode::Ask, now_ms())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }
}

#[uniffi::export]
impl SessionRuntime {
    /// Starts a project session, reusing an unused empty session when possible.
    ///
    /// # Errors
    /// Returns `EmptyInput` for a blank model, or the same storage errors as session creation.
    pub fn start_session(
        &self,
        project_id: &str,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        if model_id.trim().is_empty() {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let mut store = self.store()?;
        let project = ProjectId::new(project_id);
        let model = model(provider, model_id);
        let skip = self.open_session_ids()?;
        let can_reuse = store
            .load_project(&project)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .as_ref()
            .is_some_and(|project| {
                project.kind == ProjectKind::Project && project.archive.is_none()
            });
        let reusable = can_reuse
            .then(|| Self::reusable_session(&mut store, &project, &skip, &model))
            .transpose()?
            .flatten();
        let mut session = reusable
            .map_or_else(
                || store.create_session(&project, &model, PermissionMode::Ask, now_ms()),
                Ok,
            )
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        chat::settle_native_search(&store, &mut session)?;
        Ok(Self::session_view(&session))
    }

    /// Starts a chat session, reusing an unused empty chat when possible.
    ///
    /// # Errors
    /// Returns `EmptyInput` for a blank model, or an error when chat storage cannot be updated.
    pub fn start_chat_session(
        &self,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        if model_id.trim().is_empty() {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let mut store = self.store()?;
        let model = model(provider, model_id);
        let skip = self.open_session_ids()?;
        let reusable = store
            .chat_workspace_id()
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .map(|project| Self::reusable_session(&mut store, &project, &skip, &model))
            .transpose()?
            .flatten();
        let mut session = reusable
            .map_or_else(
                || store.create_chat_session(&model, PermissionMode::Ask, now_ms()),
                Ok,
            )
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        chat::settle_native_search(&store, &mut session)?;
        Ok(Self::chat_view(&session))
    }

    /// Deletes old empty sessions, excluding sessions with open runners.
    ///
    /// # Errors
    /// Returns an error when the store cannot list the candidate sessions.
    pub fn discard_empty_sessions(&self, min_age_ms: i64) -> Result<u32, SessionRuntimeError> {
        let cutoff = now_ms().saturating_sub(min_age_ms);
        let skip = self.open_session_ids()?;
        let ids = self
            .store()?
            .empty_session_ids(cutoff)
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let deleted = ids
            .into_iter()
            .filter(|id| !skip.iter().any(|open| open == id))
            .filter(|id| self.delete_session(id.as_str()).is_ok())
            .count();
        u32::try_from(deleted).map_err(|_| SessionRuntimeError::Unavailable)
    }
}
