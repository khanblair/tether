//! UniFFI review action and the saved reviewer-model choice.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::params;
use serde_json::json;
use tether_engine::provider_for;
use tether_engine::review::{ReviewResult, run_review};
use tether_store::{SessionRecord, Store, project_dir};
use tether_types::{MessagePart, Provider, Role, SessionId};
use tether_vcs::{DiffSpec, Repo};

use crate::views::CoreEventView;
use crate::{EventSink, ProviderView, SecretVault};

mod models;
use models::{provider_name, providers, read_review_model};

/// The client, model id, and display label chosen for a review.
type ModelChoice = (Arc<dyn tether_engine::ChatProvider>, String, String);

const REVIEW_MODEL_KEY: &str = "review_model";

/// A reviewer finding linked to a changed file and line.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReviewFindingView {
    /// Finding severity.
    pub severity: String,
    /// Repository-relative path.
    pub file: String,
    /// One-based line in the new file.
    pub line: u32,
    /// Finding text.
    pub text: String,
}

/// The review card returned by the action.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReviewView {
    /// Short reviewer summary.
    pub summary: String,
    /// Validated file-and-line findings.
    pub findings: Vec<ReviewFindingView>,
    /// Provider and model used for the review.
    pub model: String,
    /// Whether the diff was shortened before sending.
    pub truncated: bool,
}

/// A saved second-model choice.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReviewModelView {
    /// Provider serving the reviewer.
    pub provider: ProviderView,
    /// Provider model identifier.
    pub model_id: String,
}

/// A review operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ReviewRuntimeError {
    /// The session or project was not found.
    #[error("session not found")]
    NotFound,
    /// There are no uncommitted changes to review.
    #[error("there are no uncommitted changes")]
    NoChanges,
    /// The selected reviewer could not be configured.
    #[error("review model is unavailable")]
    ModelUnavailable,
    /// The reviewer returned malformed output or failed during the call.
    #[error("review failed: {reason}")]
    Failed {
        /// Plain explanation. Not named `message`: a UniFFI error field of that name clashes
        /// with the Kotlin exception's own `message`.
        reason: String,
    },
    /// Local storage was unavailable.
    #[error("review storage is unavailable")]
    Unavailable,
}

/// Owns the database, workspace root, and provider keys used by review actions.
#[derive(uniffi::Object)]
pub struct ReviewRuntime {
    database_path: String,
    workspaces_root: String,
    vault: Arc<SecretVault>,
    runtime: Arc<tokio::runtime::Runtime>,
    sink: Mutex<Option<Arc<dyn EventSink>>>,
}

#[uniffi::export]
impl ReviewRuntime {
    /// Opens the review runtime.
    ///
    /// # Errors
    /// Returns `Unavailable` when the database or runtime cannot be opened.
    #[uniffi::constructor]
    pub fn new(
        database_path: &str,
        workspaces_root: &str,
        vault: Arc<SecretVault>,
    ) -> Result<Arc<Self>, ReviewRuntimeError> {
        Store::open(Path::new(database_path)).map_err(|_| ReviewRuntimeError::Unavailable)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        Ok(Arc::new(Self {
            database_path: database_path.to_owned(),
            workspaces_root: workspaces_root.to_owned(),
            vault,
            runtime: Arc::new(runtime),
            sink: Mutex::new(None),
        }))
    }

    /// Reads the explicitly selected reviewer model, if one was saved.
    ///
    /// # Errors
    /// Returns `Unavailable` when the saved setting cannot be read.
    pub fn review_model(&self) -> Result<Option<ReviewModelView>, ReviewRuntimeError> {
        read_review_model(&self.database_path)
    }

    /// Saves the provider and model used by `/review`.
    ///
    /// # Errors
    /// Returns an error when the model id is invalid or storage is unavailable.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "The FFI method takes an owned String from Kotlin"
    )]
    pub fn set_review_model(
        &self,
        provider: ProviderView,
        model_id: String,
    ) -> Result<(), ReviewRuntimeError> {
        let model_id = model_id.trim().to_owned();
        if model_id.is_empty() || model_id.len() > 200 {
            return Err(ReviewRuntimeError::Failed {
                reason: "review model id is invalid".to_owned(),
            });
        }
        let connection = rusqlite::Connection::open(&self.database_path)
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        connection
            .execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![REVIEW_MODEL_KEY, format!("{}|{model_id}", provider_name(provider))],
            )
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        Ok(())
    }

    /// Installs the callback that receives the completed-review event.
    ///
    /// # Errors
    /// Returns `Unavailable` when the sink lock is poisoned.
    pub fn set_event_sink(&self, sink: Arc<dyn EventSink>) -> Result<(), ReviewRuntimeError> {
        self.sink
            .lock()
            .map_err(|_| ReviewRuntimeError::Unavailable)?
            .replace(sink);
        Ok(())
    }

    /// Reviews uncommitted changes with one tool-free second-model call.
    ///
    /// # Errors
    /// Returns an error when the session, repository, provider, or review response is unavailable.
    pub fn run_review(&self, session_id: &str) -> Result<ReviewView, ReviewRuntimeError> {
        let session_id = SessionId::new(session_id);
        let (session, diff) = self.review_input(&session_id)?;
        let (provider, model_id, model_label) =
            self.select_model(session.provider, &session.model_id)?;
        let result = self
            .runtime
            .block_on(run_review(provider, &model_id, &session.title, &diff))
            .map_err(|reason| ReviewRuntimeError::Failed { reason })?;
        let view = review_view(result, model_label);
        let message_id = persist_review(&self.database_path, &session_id, &view)?;
        self.emit_review_ready(&session_id, &message_id);
        Ok(view)
    }
}

impl ReviewRuntime {
    fn emit_review_ready(&self, session_id: &SessionId, message_id: &tether_types::MessageId) {
        let Ok(sink) = self.sink.lock() else {
            return;
        };
        emit_review_ready_event(sink.as_deref(), session_id, message_id);
    }
}

fn emit_review_ready_event(
    sink: Option<&dyn EventSink>,
    session_id: &SessionId,
    message_id: &tether_types::MessageId,
) {
    if let Some(sink) = sink {
        sink.on_event(CoreEventView::ReviewReady {
            session_id: session_id.as_str().to_owned(),
            message_id: message_id.as_str().to_owned(),
        });
    }
}

impl ReviewRuntime {
    fn review_input(
        &self,
        session_id: &SessionId,
    ) -> Result<(SessionRecord, String), ReviewRuntimeError> {
        let store = Store::open(Path::new(&self.database_path))
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        let session = store
            .load_session(session_id)
            .map_err(|_| ReviewRuntimeError::Unavailable)?
            .ok_or(ReviewRuntimeError::NotFound)?;
        let project = store
            .load_project(&session.project_id)
            .map_err(|_| ReviewRuntimeError::Unavailable)?
            .ok_or(ReviewRuntimeError::NotFound)?;
        let root = project_dir(Path::new(&self.workspaces_root), &project);
        let diff = Repo::open(&root)
            .map_err(|_| ReviewRuntimeError::NoChanges)?
            .diff(DiffSpec::Head)
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        (!diff.trim().is_empty())
            .then_some((session, diff))
            .ok_or(ReviewRuntimeError::NoChanges)
    }

    fn select_model(
        &self,
        session_provider: Provider,
        session_model: &str,
    ) -> Result<ModelChoice, ReviewRuntimeError> {
        if let Some(saved) = read_review_model(&self.database_path)? {
            let provider: Provider = saved.provider.into();
            let key = self.key(provider)?;
            let client =
                provider_for(provider, &key).map_err(|_| ReviewRuntimeError::ModelUnavailable)?;
            return Ok((
                client,
                saved.model_id.clone(),
                format!("{} / {}", provider.as_str(), saved.model_id),
            ));
        }
        let store = Store::open(Path::new(&self.database_path))
            .map_err(|_| ReviewRuntimeError::Unavailable)?;
        if let Some(found) = self.other_provider_choice(&store, session_provider)? {
            return Ok(found);
        }
        let key = self.key(session_provider)?;
        let client = provider_for(session_provider, &key)
            .map_err(|_| ReviewRuntimeError::ModelUnavailable)?;
        Ok((
            client,
            session_model.to_owned(),
            format!(
                "{} / {} (same model)",
                session_provider.as_str(),
                session_model
            ),
        ))
    }

    /// Picks a second model from the first other provider that has a key and a catalog.
    fn other_provider_choice(
        &self,
        store: &Store,
        session_provider: Provider,
    ) -> Result<Option<ModelChoice>, ReviewRuntimeError> {
        providers()
            .into_iter()
            .filter(|provider| *provider != session_provider)
            .map(|provider| self.catalog_choice(store, provider))
            .find_map(Result::transpose)
            .transpose()
    }

    /// Picks a model of `provider` from its catalog when the person has a key for it.
    fn catalog_choice(
        &self,
        store: &Store,
        provider: Provider,
    ) -> Result<Option<ModelChoice>, ReviewRuntimeError> {
        let first = store
            .models(provider)
            .map_err(|_| ReviewRuntimeError::Unavailable)?
            .into_iter()
            .next();
        let (Some(model), Some(client)) = (first, self.client_if_key(provider)?) else {
            return Ok(None);
        };
        let label = format!("{} / {}", provider.as_str(), model.id);
        Ok(Some((client, model.id, label)))
    }

    fn key(&self, provider: Provider) -> Result<String, ReviewRuntimeError> {
        self.key_optional(provider)?
            .ok_or(ReviewRuntimeError::ModelUnavailable)
    }

    fn key_optional(&self, provider: Provider) -> Result<Option<String>, ReviewRuntimeError> {
        self.vault
            .reveal(&format!("provider-{}", provider.as_str()))
            .map_err(|_| ReviewRuntimeError::ModelUnavailable)
    }

    fn client_if_key(
        &self,
        provider: Provider,
    ) -> Result<Option<Arc<dyn tether_engine::ChatProvider>>, ReviewRuntimeError> {
        let Some(key) = self.key_optional(provider)? else {
            return Ok(None);
        };
        provider_for(provider, &key)
            .map(Some)
            .map_err(|_| ReviewRuntimeError::ModelUnavailable)
    }
}

fn review_view(result: ReviewResult, model: String) -> ReviewView {
    ReviewView {
        summary: result.review.summary,
        findings: result
            .review
            .findings
            .into_iter()
            .map(|finding| ReviewFindingView {
                severity: severity_name(finding.severity).to_owned(),
                file: finding.path,
                line: finding.line,
                text: finding.message,
            })
            .collect(),
        model,
        truncated: result.truncated,
    }
}

fn persist_review(
    database_path: &str,
    session_id: &SessionId,
    view: &ReviewView,
) -> Result<tether_types::MessageId, ReviewRuntimeError> {
    let body = review_body(view)?;
    let mut store =
        Store::open(Path::new(database_path)).map_err(|_| ReviewRuntimeError::Unavailable)?;
    let message = store
        .append_message(
            session_id,
            Role::SystemNote,
            &[MessagePart::Text { text: body }],
            now_ms(),
        )
        .map_err(|_| ReviewRuntimeError::Unavailable)?;
    Ok(message.id)
}

fn review_body(view: &ReviewView) -> Result<String, ReviewRuntimeError> {
    serde_json::to_string(&json!({
        "kind": "review",
        "summary": view.summary,
        "findings": view.findings.iter().map(|finding| json!({
            "severity": finding.severity,
            "file": finding.file,
            "line": finding.line,
            "text": finding.text,
        })).collect::<Vec<_>>(),
        "model": view.model,
        "truncated": view.truncated,
    }))
    .map_err(|_| ReviewRuntimeError::Unavailable)
}

fn severity_name(severity: tether_quality::Severity) -> &'static str {
    match severity {
        tether_quality::Severity::Info => "info",
        tether_quality::Severity::Warn => "warn",
        tether_quality::Severity::Block => "block",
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
    use std::sync::Mutex;

    use super::*;
    use tether_quality::{ParsedReview, ReviewFinding, Severity};

    struct RecordingSink(Mutex<Vec<CoreEventView>>);

    impl EventSink for RecordingSink {
        fn on_event(&self, event: CoreEventView) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn completed_review_emits_one_ready_event() {
        let sink = RecordingSink(Mutex::new(Vec::new()));
        emit_review_ready_event(
            Some(&sink),
            &SessionId::new("session"),
            &tether_types::MessageId::new("message"),
        );
        assert_eq!(sink.0.lock().unwrap().len(), 1);
    }

    #[test]
    fn review_view_carries_structured_findings() {
        let view = review_view(
            ReviewResult {
                review: ParsedReview {
                    summary: "Needs a guard".into(),
                    findings: vec![ReviewFinding {
                        severity: Severity::Block,
                        path: "src/lib.rs".into(),
                        line: 42,
                        message: "Escapes the workspace".into(),
                    }],
                    dropped: 0,
                },
                truncated: false,
            },
            "openai / gpt-5".into(),
        );
        assert_eq!(view.summary, "Needs a guard");
        assert_eq!(view.findings[0].severity, "block");
        assert_eq!(view.findings[0].file, "src/lib.rs");
        assert_eq!(view.findings[0].line, 42);
        assert_eq!(view.findings[0].text, "Escapes the workspace");
        let transcript: serde_json::Value =
            serde_json::from_str(&review_body(&view).unwrap()).unwrap();
        assert_eq!(transcript["kind"], "review");
        assert_eq!(transcript["findings"][0]["file"], "src/lib.rs");
    }
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod review_tests;
