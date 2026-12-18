//! Saved session settings, model catalog, usage, and search for the platform.

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use tether_store::{BlobStore, StoreError};
use tether_types::{ProjectId, SessionId};

use super::{SessionRuntime, SessionRuntimeError};
use crate::storage::BLOB_MIN_AGE;
use crate::{
    ModelView, PermissionModeView, ProviderView, ReasoningEffortView, SessionRecordView,
    SessionUsageView, TranscriptHitView,
};

fn settings_error(error: &StoreError) -> SessionRuntimeError {
    match error {
        StoreError::MissingSessionRow => SessionRuntimeError::NotFound,
        StoreError::SessionBusy => SessionRuntimeError::Busy,
        StoreError::EmptySessionModel | StoreError::EmptySessionTitle => {
            SessionRuntimeError::EmptyInput
        }
        StoreError::BypassNeedsConfirmation => SessionRuntimeError::BypassNeedsConfirmation,
        _ => SessionRuntimeError::Unavailable,
    }
}

#[uniffi::export]
impl SessionRuntime {
    /// Lists models from the saved provider catalog in provider order.
    ///
    /// # Errors
    /// Returns an error when the catalog cannot be read.
    pub fn list_models(
        &self,
        provider: ProviderView,
    ) -> Result<Vec<ModelView>, SessionRuntimeError> {
        self.store()?
            .models(provider.into())
            .map(|models| models.into_iter().map(Into::into).collect())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Sets the provider and model for future turns.
    ///
    /// # Errors
    /// Returns an error for a blank model, absent session, busy session, or store failure.
    pub fn set_session_model(
        &self,
        session_id: &str,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<(), SessionRuntimeError> {
        self.store()?
            .set_session_model(
                &SessionId::new(session_id),
                provider.into(),
                model_id,
                now_ms(),
            )
            .map_err(|error| settings_error(&error))?;
        self.forget_runner(session_id)
    }

    /// Sets the saved reasoning effort, or clears it to use the model default.
    ///
    /// # Errors
    /// Returns an error for an absent or busy session, or store failure.
    pub fn set_session_reasoning(
        &self,
        session_id: &str,
        effort: Option<ReasoningEffortView>,
    ) -> Result<(), SessionRuntimeError> {
        self.store()?
            .set_session_reasoning(
                &SessionId::new(session_id),
                effort.map(Into::into),
                now_ms(),
            )
            .map_err(|error| settings_error(&error))?;
        self.forget_runner(session_id)
    }

    /// Enables or disables provider-native web search for future turns.
    ///
    /// # Errors
    /// Returns `NotFound`, `Busy`, or `Unavailable` when the setting cannot be saved.
    pub fn set_session_web_search(
        &self,
        session_id: &str,
        enabled: bool,
    ) -> Result<(), SessionRuntimeError> {
        let store = self.store()?;
        let session = store
            .load_session(&SessionId::new(session_id))
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let supported =
            tether_engine::model_supports_native_web_search(session.provider, &session.model_id);
        if enabled && !supported {
            return Err(SessionRuntimeError::Unavailable);
        }
        store
            .set_session_web_search(&SessionId::new(session_id), enabled, now_ms())
            .map_err(|error| settings_error(&error))?;
        self.forget_runner(session_id)
    }

    /// Sets the saved permission mode. The app checks biometrics before Bypass.
    ///
    /// # Errors
    /// Returns an error for an absent or busy session, or store failure.
    pub fn set_session_mode(
        &self,
        session_id: &str,
        mode: PermissionModeView,
    ) -> Result<(), SessionRuntimeError> {
        self.store()?
            .set_session_mode(&SessionId::new(session_id), mode.into(), now_ms())
            .map_err(|error| settings_error(&error))?;
        self.forget_runner(session_id)
    }

    /// Renames a session with a trimmed, nonblank title.
    ///
    /// # Errors
    /// Returns an error for a blank title, absent session, or store failure.
    pub fn rename_session(&self, session_id: &str, title: &str) -> Result<(), SessionRuntimeError> {
        self.store()?
            .rename_session(&SessionId::new(session_id), title)
            .map_err(|error| settings_error(&error))
    }

    /// Returns accumulated input, output, and cost for a session.
    ///
    /// # Errors
    /// Returns an error for an absent session or invalid stored usage.
    pub fn session_usage(&self, session_id: &str) -> Result<SessionUsageView, SessionRuntimeError> {
        let store = self.store()?;
        let id = SessionId::new(session_id);
        let usage = store
            .session_usage(&id)
            .map_err(|error| settings_error(&error))?;
        let price_known = store
            .session_price_known(&id)
            .map_err(|error| settings_error(&error))?;
        let session = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let context_window = store
            .models(session.provider)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .into_iter()
            .find(|model| model.id == session.model_id)
            .and_then(|model| model.context_window)
            .map_or(0, u64::from);
        let runner = self
            .runners
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .get(&id)
            .cloned();
        let context_tokens = runner
            .and_then(|runner| self.runtime.block_on(runner.handle.context_usage()).ok())
            .map_or(0, |usage| usage.context_tokens);
        Ok(SessionUsageView {
            tokens_in: usage.tokens_in,
            tokens_out: usage.tokens_out,
            cost_micros: usage.cost_micros,
            price_known,
            context_tokens,
            context_window,
        })
    }

    /// Archives a session or restores it. An archived session leaves the lists and
    /// search, and its activity time does not change.
    ///
    /// # Errors
    /// Returns an error for an absent or busy session, or store failure.
    pub fn archive_session(
        &self,
        session_id: &str,
        archived: bool,
    ) -> Result<(), SessionRuntimeError> {
        self.store()?
            .set_session_archived(&SessionId::new(session_id), archived)
            .map_err(|error| settings_error(&error))?;
        self.forget_runner(session_id)
    }

    /// Sets a session's pin without changing its activity time or interrupting a turn.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown session, or `Unavailable` for a store error.
    pub fn pin_session(&self, session_id: String, pinned: bool) -> Result<(), SessionRuntimeError> {
        self.store()?
            .set_session_pinned(&SessionId::new(session_id), pinned)
            .map_err(|error| match error {
                StoreError::MissingSessionRow => SessionRuntimeError::NotFound,
                _ => SessionRuntimeError::Unavailable,
            })
    }

    /// Deletes a session with its messages, checkpoints, and todos. Refused while a
    /// turn runs.
    ///
    /// # Errors
    /// Returns an error for an absent or busy session, or store failure.
    pub fn delete_session(&self, session_id: &str) -> Result<(), SessionRuntimeError> {
        let store = self.store()?;
        let chat_folder = self.chat_folder_of(&store, &SessionId::new(session_id))?;
        store
            .delete_session(&SessionId::new(session_id))
            .map_err(|error| settings_error(&error))?;
        if let Some(folder) = chat_folder {
            drop(std::fs::remove_dir_all(folder));
        }
        self.forget_runner(session_id)?;
        self.project_roots
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .remove(&SessionId::new(session_id));
        drop(std::fs::remove_dir_all(
            self.files_root.join("attachments").join(session_id),
        ));
        let keep = store
            .referenced_blob_hashes()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let blobs = BlobStore::open(self.files_root.join("blobs"))
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        blobs
            .prune_unreferenced(&keep, BLOB_MIN_AGE)
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        Ok(())
    }

    /// Lists a project's archived sessions by newest activity.
    ///
    /// # Errors
    /// Returns an error when the project is absent or storage cannot be read.
    pub fn list_archived_sessions(
        &self,
        project_id: &str,
    ) -> Result<Vec<SessionRecordView>, SessionRuntimeError> {
        let store = self.store()?;
        let id = ProjectId::new(project_id);
        if store
            .load_project(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .is_none()
        {
            return Err(SessionRuntimeError::NotFound);
        }
        store
            .list_archived_sessions(&id)
            .map(|sessions| {
                sessions
                    .into_iter()
                    .map(|session| super::SessionRuntime::session_view(&session))
                    .collect()
            })
            .map_err(|error| settings_error(&error))
    }

    /// Finds sessions in one project by title or live message text.
    ///
    /// # Errors
    /// Returns an error for an absent project or unreadable store.
    pub fn search_sessions(
        &self,
        project_id: &str,
        query: &str,
    ) -> Result<Vec<SessionRecordView>, SessionRuntimeError> {
        let store = self.store()?;
        let id = ProjectId::new(project_id);
        if store
            .load_project(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .is_none()
        {
            return Err(SessionRuntimeError::NotFound);
        }
        store
            .search_sessions(&id, query)
            .map(|sessions| {
                sessions
                    .into_iter()
                    .map(|session| super::SessionRuntime::session_view(&session))
                    .collect()
            })
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Finds a phrase in live transcript text; the last word may be a word start.
    ///
    /// # Errors
    /// Returns an error when the transcript index cannot be read.
    pub fn search_transcripts(
        &self,
        phrase: &str,
        limit: u32,
    ) -> Result<Vec<TranscriptHitView>, SessionRuntimeError> {
        self.store()?
            .session_search(phrase, limit.min(50) as usize)
            .map(|hits| hits.into_iter().map(Into::into).collect())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }
}

impl SessionRuntime {
    pub(super) fn forget_runner(&self, session_id: &str) -> Result<(), SessionRuntimeError> {
        let id = SessionId::new(session_id);
        if let Some(runner) = self
            .runners
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .remove(&id)
        {
            super::open_registry::unregister(&id);
            runner.shutdown_background();
            runner.valid.store(false, Ordering::Release);
        }
        Ok(())
    }
}

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

pub(super) fn map_rewind_error(error: &tether_engine::SessionActorError) -> SessionRuntimeError {
    use tether_engine::{RewindError, SessionActorError};
    match error {
        SessionActorError::Rewind(RewindError::Store(
            tether_store::StoreError::MissingCheckpoint
            | tether_store::StoreError::MissingCheckpointMessage,
        )) => SessionRuntimeError::NotFound,
        SessionActorError::Rewind(RewindError::CorruptSnapshot) => {
            SessionRuntimeError::CorruptSnapshot
        }
        SessionActorError::Rewind(RewindError::SnapshotPruned) => {
            SessionRuntimeError::CheckpointUnavailable
        }
        SessionActorError::Rewind(RewindError::InvalidPath) => SessionRuntimeError::InvalidPath,
        _ => SessionRuntimeError::Unavailable,
    }
}
