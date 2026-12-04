//! UniFFI entry point for session creation, transcript reads, and plain chat turns.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::approvals::ApprovalBroker;
use crate::{
    CheckpointView, EventSink, MessagePartView, MessageView, ProviderView, SecretVault,
    SessionRecordView,
};
use tether_engine::SessionHandle;
use tether_engine::prompt::PromptSources;
use tether_store::SessionRecord;
use tether_store::Store;
#[cfg(test)]
use tether_types::Provider;
use tether_types::{ModelRef, PermissionMode, ProjectId, SessionId};

#[path = "sessions/provider.rs"]
mod provider;
use provider::{provider_key, session_provider_factory};
#[path = "sessions/environment.rs"]
mod environment;
#[cfg(test)]
#[path = "sessions/environment_tests.rs"]
mod environment_tests;
#[cfg(test)]
#[path = "sessions/live_tests.rs"]
mod live_tests;
#[path = "sessions/new_session.rs"]
mod new_session;
#[path = "sessions/open.rs"]
mod open;
#[path = "sessions/processes.rs"]
mod processes;
#[path = "sessions/prompt.rs"]
mod prompt;
#[path = "sessions/recovery.rs"]
mod recovery;
mod rewind_message;
mod runner_turns;
mod runs;
#[path = "sessions/tool_results.rs"]
mod tool_results;
mod types;
#[path = "sessions/user_runs.rs"]
mod user_runs;
#[path = "sessions/ux.rs"]
mod ux;
pub use recovery::recover_interrupted_sessions;
pub use types::{ImageInput, SessionRuntimeError};
use ux::now_ms;

/// Owns the process runtime. Building it does not change saved turn status;
/// call `recover_interrupted_sessions` once at process start instead.
#[derive(uniffi::Object)]
pub struct SessionRuntime {
    database_path: String,
    vault: Arc<SecretVault>,
    sink: Arc<dyn EventSink>,
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) runners: Mutex<HashMap<SessionId, Arc<SessionRunner>>>,
    pub(crate) project_roots: Mutex<HashMap<SessionId, PathBuf>>,
    pub(crate) broker: Arc<ApprovalBroker>,
    pub(crate) files_root: PathBuf,
    pub(crate) network: Arc<tether_engine::network::NetworkControl>,
    pub(crate) notify: Arc<crate::notify::NotifyState>,
    pub(crate) mcp_manager: Arc<tether_engine::McpManager>,
    pub(crate) linux_shell_slot: Arc<crate::shell::ShellSlot>,
}

#[uniffi::export]
impl SessionRuntime {
    /// Opens the session database and starts the actor runtime.
    ///
    /// # Errors
    /// Returns an error when the database or runtime cannot start.
    #[uniffi::constructor]
    pub fn new(
        database_path: &str,
        vault: Arc<SecretVault>,
        sink: Arc<dyn EventSink>,
    ) -> Result<Arc<Self>, SessionRuntimeError> {
        let store =
            Store::open(Path::new(database_path)).map_err(|_| SessionRuntimeError::Unavailable)?;
        let mcp_manager = crate::mcp::manager_from_store(&store, &vault)
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let files_root = prompt::files_root(Path::new(database_path));
        Ok(Arc::new(Self {
            database_path: database_path.into(),
            vault,
            sink,
            runtime: Arc::new(runtime),
            runners: Mutex::new(HashMap::new()),
            project_roots: Mutex::new(HashMap::new()),
            broker: Arc::new(ApprovalBroker::new()),
            files_root,
            network: Arc::new(tether_engine::network::NetworkControl::new()),
            notify: Arc::new(crate::notify::NotifyState::new()),
            mcp_manager,
            linux_shell_slot: crate::shell::ShellSlot::new(),
        }))
    }

    /// Creates a session in a project already saved by the project store.
    ///
    /// # Errors
    /// Returns an error for an empty model or a missing project.
    pub fn create_session(
        &self,
        project_id: &str,
        provider: ProviderView,
        model_id: &str,
    ) -> Result<SessionRecordView, SessionRuntimeError> {
        if model_id.trim().is_empty() {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let mut store = self.store()?;
        let mut session = store
            .create_session(
                &ProjectId::new(project_id),
                &ModelRef {
                    provider: provider.into(),
                    model_id: model_id.into(),
                },
                PermissionMode::Ask,
                now_ms(),
            )
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        if !tether_engine::model_supports_native_web_search(session.provider, &session.model_id) {
            store
                .set_session_web_search(&session.id, false, now_ms())
                .map_err(|_| SessionRuntimeError::Unavailable)?;
            session.web_search = false;
        }
        Ok(Self::session_view(&session))
    }

    /// Reads saved session settings, including a recovered Interrupted status.
    ///
    /// # Errors
    /// Returns an error when the session is absent or unreadable.
    pub fn load_session(&self, session_id: &str) -> Result<SessionRecordView, SessionRuntimeError> {
        let store = self.store()?;
        store
            .load_session(&SessionId::new(session_id))
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .map(|session| Self::session_view(&session))
            .ok_or(SessionRuntimeError::NotFound)
    }

    /// Reports whether the selected model accepts image input.
    ///
    /// # Errors
    /// Returns `NotFound` when the session is absent or `Unavailable` when the catalog cannot be read.
    pub fn model_supports_images(&self, session_id: &str) -> Result<bool, SessionRuntimeError> {
        let store = self.store()?;
        let id = SessionId::new(session_id);
        let session = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        Ok(store
            .models(session.provider)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .into_iter()
            .find(|model| model.id == session.model_id)
            .is_some_and(|model| model.caps.images == tether_types::Support::Yes))
    }

    /// Lists a project's sessions by newest activity.
    ///
    /// # Errors
    /// Returns an error when the project is absent or storage cannot be read.
    pub fn list_sessions(
        &self,
        project_id: String,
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
            .list_sessions(&id)
            .map(|sessions| {
                sessions
                    .into_iter()
                    .map(|session| Self::session_view(&session))
                    .collect()
            })
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Returns the first model id in the saved provider catalog, if any.
    ///
    /// # Errors
    /// Returns an error when the catalog cannot be read.
    pub fn default_model(
        &self,
        provider: ProviderView,
    ) -> Result<Option<String>, SessionRuntimeError> {
        self.store()?
            .models(provider.into())
            .map(|models| models.into_iter().next().map(|model| model.id))
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Reads the saved transcript in message order.
    ///
    /// # Errors
    /// Returns an error when the session is absent or the database is unreadable.
    pub fn transcript(&self, session_id: &str) -> Result<Vec<MessageView>, SessionRuntimeError> {
        let store = self.store()?;
        let id = SessionId::new(session_id);
        if store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .is_none()
        {
            return Err(SessionRuntimeError::NotFound);
        }
        let attachments = self.files_root.join("attachments");
        store
            .messages(&id)
            .map(|messages| {
                messages
                    .into_iter()
                    .map(|message| with_image_paths(message.into(), &attachments, session_id))
                    .collect()
            })
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Lists the session's checkpoints from newest to oldest.
    ///
    /// # Errors
    /// Returns an error when the session is absent or the database cannot be read.
    pub fn list_checkpoints(
        &self,
        session_id: &str,
    ) -> Result<Vec<CheckpointView>, SessionRuntimeError> {
        let store = self.store()?;
        let id = SessionId::new(session_id);
        if store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .is_none()
        {
            return Err(SessionRuntimeError::NotFound);
        }
        store
            .list_checkpoints(&id)
            .map(|checkpoints| checkpoints.into_iter().map(Into::into).collect())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Opens one session actor using its saved provider key.
    ///
    /// # Errors
    /// Returns an error when the session or key is absent, or the provider cannot start.
    pub fn open_session(
        &self,
        session_id: &str,
    ) -> Result<Arc<SessionRunner>, SessionRuntimeError> {
        self.open(session_id, None)
    }

    /// Opens a session with guarded tools rooted in its saved project workspace.
    ///
    /// # Errors
    /// Returns an error when the project folder, session, or provider key is unavailable.
    pub fn open_session_with_workspace(
        &self,
        session_id: &str,
        workspaces_root: &str,
    ) -> Result<Arc<SessionRunner>, SessionRuntimeError> {
        self.open(session_id, Some(Path::new(workspaces_root)))
    }
}

impl SessionRuntime {
    pub(crate) fn vault(&self) -> &SecretVault {
        &self.vault
    }

    pub(crate) fn session_view(session: &SessionRecord) -> SessionRecordView {
        let mut view = SessionRecordView::from(session.clone());
        view.web_search_supported =
            tether_engine::model_supports_native_web_search(session.provider, &session.model_id);
        view
    }

    pub(crate) fn session_sink(&self) -> Arc<dyn tether_engine::EventSink> {
        Arc::new(crate::notify::SessionSink {
            sink: Arc::clone(&self.sink),
            state: Arc::clone(&self.notify),
        })
    }

    pub(crate) fn store(&self) -> Result<Store, SessionRuntimeError> {
        Store::open(Path::new(&self.database_path)).map_err(|_| SessionRuntimeError::Unavailable)
    }

    fn global_instructions_path(&self) -> PathBuf {
        self.files_root.join("instructions").join("GLOBAL.md")
    }

    fn prompt_sources(
        &self,
        project_name: &str,
        project_root: Option<PathBuf>,
        skills_index: Option<String>,
    ) -> PromptSources {
        PromptSources {
            project_name: project_name.to_owned(),
            project_root,
            memory_root: Some(self.files_root.join("memory")),
            vault_root: Some(self.files_root.join("memory").join("vault")),
            global_instructions_path: Some(self.global_instructions_path()),
            skills_index,
            ..PromptSources::default()
        }
    }
}

/// A running actor for one session.
#[derive(uniffi::Object)]
pub struct SessionRunner {
    pub(crate) handle: SessionHandle,
    runtime: Arc<tokio::runtime::Runtime>,
    valid: AtomicBool,
    pub(crate) background: Option<Arc<tether_engine::BackgroundProcesses>>,
    pub(crate) session_id: SessionId,
    pub(crate) provider: tether_types::Provider,
    pub(crate) image_support: tether_types::Support,
    pub(crate) attachments_root: PathBuf,
}

impl SessionRunner {
    pub(crate) fn shutdown_background(&self) {
        if let Some(background) = &self.background {
            background.shutdown();
        }
    }
}

impl Drop for SessionRunner {
    fn drop(&mut self) {
        self.shutdown_background();
    }
}

/// Points each stored image part at its attachment file for this session.
fn with_image_paths(mut view: MessageView, attachments: &Path, session_id: &str) -> MessageView {
    for part in &mut view.parts {
        if let MessagePartView::ImageRef {
            blob_hash,
            media_type,
            path,
        } = part
        {
            *path = crate::attachments::path(attachments, session_id, blob_hash, media_type)
                .to_string_lossy()
                .into_owned();
        }
    }
    view
}

#[cfg(test)]
#[path = "sessions/session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sessions/reasoning_tests.rs"]
mod reasoning_tests;

#[cfg(test)]
#[path = "sessions/archive_tests.rs"]
mod archive_tests;
#[cfg(test)]
#[path = "sessions/pin_tests.rs"]
mod pin_tests;
#[cfg(test)]
#[path = "sessions/process_tests.rs"]
mod process_tests;
#[cfg(test)]
mod rewind_message_tests;
#[cfg(test)]
mod slow_bypass_tests;
