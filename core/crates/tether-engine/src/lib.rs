//! Engine: sessions, turn loop, permissions, executor router, checkpoints.

//! P0 holds only the version and the event hand-off used by the FFI layer.

mod budget;
mod checkpoint_capture;
pub mod commands;
pub mod config;
pub mod context;
pub mod environment;
pub mod environment_notice;
#[cfg(test)]
mod environment_notice_tests;
#[cfg(test)]
mod environment_tests;
pub mod executors;
#[cfg(test)]
mod hand_edit_tests;
pub mod network;
pub mod notify;
mod path_utils;
pub mod permissions;
pub mod project_profile;
#[cfg(test)]
mod project_profile_tests;
pub mod prompt;
mod provider_connection;
pub mod quality;
pub mod review;
mod rewind;
#[cfg(test)]
mod s7_cross_area_tests;
mod session;
#[cfg(test)]
mod session_compaction_tests;
mod session_provider;
#[cfg(test)]
mod session_reasoning_tests;
#[cfg(test)]
mod session_rewind_tests;
#[cfg(test)]
mod session_stream_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod session_tool_tests;
#[cfg(test)]
mod session_usage_tests;
mod tool_loop;
pub mod updates;
mod usage;

pub use checkpoint_capture::capture_checkpoint;
pub use environment::{EnvironmentReport, EnvironmentSource, NoEnvironment};
pub use executors::{
    BackgroundProcesses, BackgroundStart, LinuxRunnerLike, ProcessSnapshot, ProcessTools,
    detect_port,
};
pub use provider_connection::{ProviderCheck, check_provider, provider_test_targets};
pub use quality::{
    ProcessLinterRunner, QualityCommitGate, TimedLinterRunner, draft_commit_message,
};
pub use rewind::{RewindError, RewindScope, rewind_checkpoint, rewind_conversation_only};
pub use session::{
    ImageAttachment, ProviderFactory, SessionActor, SessionActorError, SessionActorOptions,
    SessionContextUsage, SessionHandle, ToolRuntime,
};
pub use session_provider::{model_supports_native_web_search, provider_for};
pub use tether_providers::ChatProvider;
pub use tether_providers::ToolSpec;
pub use tool_loop::artifact_tools::{
    ArtifactInfo, ArtifactSource, ArtifactText, ArtifactToolError, ArtifactTools, NewArtifact,
};
pub use tool_loop::ci_tools::{CiLogResult, CiLogsRequest, CiRunService, CiTools};
#[cfg(test)]
pub(crate) use tool_loop::fence_tool_result;
pub use tool_loop::git_tools::{
    CommitError, CommitGate, CommitInput, CommitOptions, CommitResult, CommitStaging, GateFinding,
    GateSeverity, GitIdentityReader, GitRemoteWriter, GitTools, GitToolsConfig,
    GithubClientFactory, TransportFactory, commit_with_gates,
};
pub use tool_loop::knowledge_tools::{KnowledgeTools, SkillCatalogSource, staged_skill_change};
pub use tool_loop::mcp_tools::{
    GoogleTools, McpAddHandler, McpAddOutcome, McpAddRequest, McpAddTarget, McpApproval,
    McpHeaderSpec, McpManager, McpServerAdder, McpServerDefinition, McpServerSnapshot,
    McpServerStatus, McpServerSummary, McpTestOutcome, McpToolSetting, McpToolsHandler,
    McpTransportFactory, McpUpdateRequest, WebTools,
};
pub use tool_loop::session_tools::{SESSION_TOOL_SPECS, SessionToolSpec, SessionTools};
pub use tool_loop::{
    EnvironmentTool, ExecuteContext, PrepareContext, PreparedCall, RegistryError, ToolHandler,
    ToolOutput, ToolRegistry,
};
pub use tool_loop::{ToolLoop, ToolLoopContext, ToolLoopResult};

use std::sync::Arc;

pub use tether_providers::BoxFuture;
use tether_types::CoreEvent;
use tether_types::{ApprovalKind, SessionId, ToolCallId};
pub use tether_types::{QuestionItem, QuestionOption};
use tokio_util::sync::CancellationToken;

/// The prepared action shown to the user before approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    /// Session that owns the call.
    pub session_id: SessionId,
    /// Provider call identifier.
    pub tool_call_id: ToolCallId,
    /// The approval surface shown by the app.
    pub kind: ApprovalKind,
    /// Tool name.
    pub tool: String,
    /// Guarded display target.
    pub target: String,
}

/// A question the platform may answer while a tool turn waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionRequest {
    /// Session that owns the question.
    pub session_id: SessionId,
    /// Provider call identifier.
    pub tool_call_id: ToolCallId,
    /// Questions shown together in one form.
    pub questions: Vec<QuestionItem>,
}

impl QuestionRequest {
    /// Creates a request from the original single-question contract.
    #[must_use]
    pub fn single(
        session_id: SessionId,
        tool_call_id: ToolCallId,
        question: String,
        options: Vec<String>,
        allow_other: bool,
    ) -> Self {
        Self {
            session_id,
            tool_call_id,
            questions: vec![QuestionItem {
                header: None,
                question,
                multi_select: false,
                options: options
                    .into_iter()
                    .map(|label| QuestionOption {
                        label,
                        description: None,
                    })
                    .collect(),
                allow_other,
            }],
        }
    }
}

/// The answer returned by the platform for a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Structured answers, one for each requested question.
    Answers(Vec<QuestionAnswer>),
    /// The question ended without an answer.
    Cancelled,
}

/// One structured answer to a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionAnswer {
    /// Labels selected from the available options.
    pub choices: Vec<String>,
    /// Text entered through the Other field.
    pub text: Option<String>,
    /// Whether the user asked the agent to decide.
    pub skipped: bool,
}

/// Resolves questions without blocking the tool loop thread.
pub trait Asker: Send + Sync {
    /// Reports whether the platform can display an interactive question.
    fn interactive(&self) -> bool {
        true
    }

    /// Waits for an answer or resolves as cancelled when cancellation fires.
    fn ask(&self, request: QuestionRequest, cancel: CancellationToken) -> BoxFuture<'_, Answer>;
}

/// The user's answer to an approval request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalAnswer {
    /// The call may run, optionally creating a project rule.
    Allow {
        /// Whether the user selected Always allow.
        always: bool,
    },
    /// The call may run after an approval notification action.
    AllowFromNotification {
        /// Whether the user selected Always allow.
        always: bool,
    },
    /// The call must not run.
    Deny {
        /// Optional user-provided explanation.
        reason: Option<String>,
    },
    /// The call was denied from an approval notification.
    DenyFromNotification {
        /// Optional user-provided explanation.
        reason: Option<String>,
    },
}

/// Resolves approval requests without blocking the tool loop thread.
pub trait Approver: Send + Sync {
    /// Reports whether the platform can display an interactive approval.
    fn interactive(&self) -> bool {
        true
    }

    /// Waits for an answer or resolves as denied when cancellation fires.
    fn decide(
        &self,
        request: ApprovalRequest,
        cancel: CancellationToken,
    ) -> BoxFuture<'_, ApprovalAnswer>;
}

impl<F> Approver for F
where
    F: Fn(&str, &str) -> bool + Send + Sync,
{
    fn decide(
        &self,
        request: ApprovalRequest,
        _cancel: CancellationToken,
    ) -> BoxFuture<'_, ApprovalAnswer> {
        let answer = if self(request.tool.as_str(), request.target.as_str()) {
            ApprovalAnswer::Allow { always: false }
        } else {
            ApprovalAnswer::Deny { reason: None }
        };
        Box::pin(async move { answer })
    }
}

/// Core version. Equals the app version; the device test `NativeLibraryTest` checks that they match.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Receives events from the engine. The FFI layer implements this for the platform.
pub trait EventSink: Send + Sync {
    /// Called once per event, on the thread that produced it.
    fn on_event(&self, event: CoreEvent);
}

/// The engine entry point. It will own sessions, the store, and config.
pub struct Core {
    sink: Arc<dyn EventSink>,
}

impl Core {
    /// Creates the core and announces it with a `Ready` event.
    pub fn new(sink: Arc<dyn EventSink>) -> Self {
        sink.on_event(CoreEvent::Ready {
            version: VERSION.to_owned(),
        });
        Self { sink }
    }

    /// Emits a `Test` event. Used by P0 to prove the event path end to end.
    pub fn emit_test_event(&self, message: String) {
        self.sink.on_event(CoreEvent::Test { message });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<CoreEvent>>);

    impl EventSink for Recorder {
        fn on_event(&self, event: CoreEvent) {
            self.0.lock().expect("lock").push(event);
        }
    }

    #[test]
    fn new_core_announces_ready_then_test_events_flow() {
        let recorder = Arc::new(Recorder::default());
        let core = Core::new(recorder.clone());
        core.emit_test_event("ping".into());

        let events = recorder.0.lock().expect("lock").clone();
        assert_eq!(
            events,
            vec![
                CoreEvent::Ready {
                    version: VERSION.to_owned()
                },
                CoreEvent::Test {
                    message: "ping".into()
                },
            ]
        );
    }
}
