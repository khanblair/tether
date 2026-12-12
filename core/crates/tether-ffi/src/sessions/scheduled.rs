//! Sessions made for scheduled runs. A run's session is created hidden from the session lists,
//! and the sessions of runs made before that flag existed are hidden after the fact.

use tether_store::{SessionOrigin, SessionRecord, Store};
use tether_types::{ModelRef, PermissionMode, ProjectId, SessionId};

use super::{SessionRuntime, SessionRuntimeError, chat, now_ms};
use crate::{ProviderView, SessionRecordView};

impl SessionRuntime {
    fn validate_model_id(model_id: &str) -> Result<(), SessionRuntimeError> {
        if model_id.trim().is_empty() {
            return Err(SessionRuntimeError::EmptyInput);
        }
        Ok(())
    }

    fn create_session_in_store(
        store: &mut Store,
        project_id: &ProjectId,
        provider: ProviderView,
        model_id: &str,
        origin: SessionOrigin,
    ) -> Result<SessionRecord, SessionRuntimeError> {
        let mut session = store
            .create_session_with_origin(
                project_id,
                &ModelRef {
                    provider: provider.into(),
                    model_id: model_id.into(),
                },
                PermissionMode::Ask,
                now_ms(),
                origin,
            )
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        chat::settle_native_search(store, &mut session)?;
        Ok(session)
    }

    /// Creates a session with the requested origin.
    pub(super) fn create_session_with_origin(
        &self,
        project_id: &str,
        provider: ProviderView,
        model_id: &str,
        origin: SessionOrigin,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        Self::validate_model_id(model_id)?;
        let mut store = self.store()?;
        let session = Self::create_session_in_store(
            &mut store,
            &ProjectId::new(project_id),
            provider,
            model_id,
            origin,
        )?;
        Ok(Self::session_view(&session))
    }
}

#[uniffi::export]
impl SessionRuntime {
    /// Creates a session for one scheduled run. It is always new, and every session list, count,
    /// and search leaves it out. Loading it by id still works.
    ///
    /// # Errors
    /// Returns an error for an empty model or a missing project.
    pub fn create_scheduled_session(
        &self,
        project_id: &str,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        self.create_session_with_origin(project_id, provider, model_id, SessionOrigin::Schedule)
    }

    /// Creates a new scheduled session in the hidden chat workspace.
    ///
    /// # Errors
    /// Returns `EmptyInput` for an empty model, or `Unavailable` when chat storage fails.
    pub fn create_scheduled_chat_session(
        &self,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        Self::validate_model_id(model_id)?;
        let mut store = self.store()?;
        let workspace = store
            .chat_workspace(now_ms())
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let session = Self::create_session_in_store(
            &mut store,
            &workspace.id,
            provider,
            model_id,
            SessionOrigin::Schedule,
        )?;
        Ok(Self::chat_view(&session))
    }

    /// Marks existing sessions as scheduled-run sessions. Unknown ids are ignored.
    ///
    /// # Errors
    /// Returns an error when the database cannot be opened or updated.
    pub fn mark_sessions_scheduled(
        &self,
        session_ids: Vec<String>,
    ) -> Result<(), SessionRuntimeError> {
        let store = self.store()?;
        let session_ids = session_ids
            .into_iter()
            .map(SessionId::new)
            .collect::<Vec<_>>();
        store
            .mark_sessions_scheduled(&session_ids)
            .map_err(|_| SessionRuntimeError::Unavailable)
    }
}
