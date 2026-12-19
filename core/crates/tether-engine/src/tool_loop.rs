//! Bounded provider and tool exchange with saved messages and edit checkpoints.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tether_providers::{ChatProvider, ChatRequest, ChatRequestOptions, ToolSpec};
use tether_store::{BlobStore, Store};
use tether_types::{
    CoreError, CoreEvent, Message, PermissionMode, SessionId, SessionStatus, UsageSnapshot,
};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use crate::EventSink;
use crate::quality::{PendingChange, QualityGate};

use self::offload::char_boundary_at_or_before;
#[cfg(test)]
use crate::permissions;
mod approval;
pub(crate) mod artifact_tools;
pub(crate) mod ci_tools;
mod environment_tool;
mod exchange;
mod execution;
mod explore_tools;
mod file_tools;
pub(crate) mod git_tools;
pub(crate) mod knowledge_tools;
pub(crate) mod mcp_tools;
mod network;
mod offload;
mod quality_report;
mod registry;
#[cfg(test)]
pub(crate) use registry::fence::fence_tool_result;
pub(crate) use registry::fence::{fence_history, fence_last_result};
pub(crate) mod session_tools;
mod streak;
mod stream;
pub use environment_tool::EnvironmentTool;
pub use registry::{
    ExecuteContext, PrepareContext, PreparedCall, RegistryError, ToolHandler, ToolOutput,
    ToolRegistry,
};
#[cfg(test)]
#[path = "tool_loop/late_tools_tests.rs"]
mod late_tools_tests;
#[cfg(test)]
mod mcp_add_loop_tests;
#[cfg(test)]
mod mcp_update_loop_tests;
#[cfg(test)]
mod network_tests;
#[cfg(test)]
mod offload_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod prefixed_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
#[path = "tool_loop/stream_tests.rs"]
mod stream_tests;
#[cfg(test)]
mod tests;

/// One exchange is one provider response that asks for tools, plus running those calls.
const MAX_EXCHANGES: usize = 60;
const MAX_CALLS_PER_EXCHANGE: usize = 16;
const MAX_ARGUMENT_BYTES: usize = 256 * 1024;
const MAX_RESULT_CHARS: usize = 16 * 1024;
const RESULT_HEAD_BYTES: usize = 4 * 1024;
const RESULT_TAIL_BYTES: usize = 1024;
const TEXT_BATCH_CHARS: usize = 64;
const TEXT_BATCH_MS: u64 = 32;

/// The completed exchange, including messages already saved by the loop.
#[derive(Debug)]
pub struct ToolLoopResult {
    /// Original messages and every generated assistant and tool message.
    pub messages: Vec<Message>,
    /// The final assistant reply.
    pub final_text: String,
    /// Number of provider responses.
    pub exchanges: usize,
    /// Token usage across provider responses in this turn.
    pub usage: UsageSnapshot,
}

/// Runs a guarded set of file tools against successive model responses.
pub struct ToolLoop {
    guard: PathGuard,
    registry: ToolRegistry,
    quality: Arc<QualityGate>,
    explorer: Arc<explore_tools::ExploreTools>,
}

/// Data and policy shared by one tool turn.
pub struct ToolLoopContext<'a> {
    /// Session whose transcript and checkpoints receive the exchange.
    pub session_id: &'a SessionId,
    /// Session database used to commit every completed message.
    pub store: &'a mut Store,
    /// Private content-addressed blob folder.
    pub blobs: &'a BlobStore,
    /// Stops provider requests and prevents further tools.
    pub cancel: CancellationToken,
    /// Resolves user approval requests.
    pub approver: &'a dyn crate::Approver,
    /// Reads the actor's current permission mode for each call.
    pub mode: &'a (dyn Fn() -> PermissionMode + Send + Sync),
    /// Receives visible tool proposals and streamed reply events.
    pub sink: Option<&'a dyn crate::EventSink>,
}

struct AskInput<'a> {
    id: &'a tether_types::ToolCallId,
    project_id: &'a tether_types::ProjectId,
    anchor: &'a tether_types::MessageId,
}

/// Budget gate and provider options for one tool turn.
#[derive(Clone, Copy)]
pub(crate) struct TurnOptions<'a> {
    /// Gate checked before each provider request; `None` skips the check.
    pub(crate) budget: Option<&'a crate::budget::BudgetGate>,
    /// Provider image and web-search options.
    pub(crate) options: &'a ChatRequestOptions,
}

pub(crate) struct UsageTarget<'a> {
    pub(crate) store: &'a mut Store,
    pub(crate) session: tether_store::SessionRecord,
    pub(crate) sink: &'a dyn EventSink,
}

pub(crate) struct LoopLimits {
    pub(crate) max_exchanges: usize,
    pub(crate) max_tool_calls: Option<usize>,
    pub(crate) deadline: Option<std::time::Instant>,
}

pub(crate) struct LoopOptions<'a> {
    pub(crate) turn: TurnOptions<'a>,
    pub(crate) limits: LoopLimits,
    pub(crate) usage_target: Option<UsageTarget<'a>>,
}

impl Default for LoopLimits {
    fn default() -> Self {
        Self {
            max_exchanges: MAX_EXCHANGES,
            max_tool_calls: None,
            deadline: None,
        }
    }
}

/// The call, project, and permission mode for one network check.
struct NetworkInput<'a> {
    project_id: &'a tether_types::ProjectId,
    id: &'a tether_types::ToolCallId,
    mode: PermissionMode,
}

struct ToolExecution {
    text: String,
    changes: Vec<PendingChange>,
}

impl ToolLoop {
    /// Binds all tool calls to one validated workspace.
    #[must_use]
    pub fn new(guard: PathGuard) -> Self {
        let explorer = Arc::new(explore_tools::ExploreTools::new());
        Self {
            registry: registry::default_registry(guard.clone()),
            quality: Arc::new(QualityGate::new(guard.clone())),
            guard,
            explorer,
        }
    }

    /// Binds all tool calls to one workspace and adds handlers from later phases.
    /// The file tools come first; a name an extra handler shares with another is an error.
    ///
    /// # Errors
    /// Returns [`registry::RegistryError`] when two handlers claim one tool name.
    pub fn with_handlers(
        guard: PathGuard,
        extra: Vec<std::sync::Arc<dyn registry::ToolHandler>>,
    ) -> Result<Self, registry::RegistryError> {
        Self::with_handlers_and_linter(guard, extra, None)
    }

    /// Binds handlers and an optional sandbox linter to one workspace.
    ///
    /// # Errors
    /// Returns [`registry::RegistryError`] when two handlers claim one tool name.
    pub fn with_handlers_and_linter(
        guard: PathGuard,
        extra: Vec<std::sync::Arc<dyn registry::ToolHandler>>,
        linter: Option<Arc<dyn tether_quality::LinterRunner>>,
    ) -> Result<Self, registry::RegistryError> {
        let explorer = Arc::new(explore_tools::ExploreTools::new());
        Ok(Self {
            registry: registry::registry_with(guard.clone(), extra)?,
            quality: Arc::new(match linter {
                Some(linter) => QualityGate::new(guard.clone())
                    .with_linter(linter, std::time::Duration::from_secs(10)),
                None => QualityGate::new(guard.clone()),
            }),
            guard,
            explorer,
        })
    }

    pub(crate) fn read_only(guard: PathGuard) -> Self {
        Self {
            registry: registry::read_only(guard.clone()),
            quality: Arc::new(QualityGate::new(guard.clone())),
            guard,
            explorer: Arc::new(explore_tools::ExploreTools::new()),
        }
    }

    /// Tool contracts sent to the provider.
    #[must_use]
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.registry.specs()
    }

    /// Runs responses until the model ends its turn or the exchange cap is reached.
    /// The context's approval callback receives the exact target before a mutation.
    ///
    /// # Errors
    /// Returns provider, cancellation, or malformed-stream errors. Individual tool
    /// failures become tool results so the model can recover.
    pub async fn run(
        &self,
        provider: Arc<dyn ChatProvider>,
        request: ChatRequest,
        context: &mut ToolLoopContext<'_>,
    ) -> Result<ToolLoopResult, CoreError> {
        self.run_inner(
            provider,
            request,
            context,
            LoopOptions {
                turn: TurnOptions {
                    budget: None,
                    options: &ChatRequestOptions::default(),
                },
                limits: LoopLimits::default(),
                usage_target: None,
            },
        )
        .await
    }

    /// Runs a tool turn with provider image and web-search options.
    /// A budget gate, when given, is checked before each provider request.
    ///
    /// # Errors
    /// Returns the first provider, storage, permission, or tool error.
    pub(crate) async fn run_with_budget_options(
        &self,
        provider: Arc<dyn ChatProvider>,
        request: ChatRequest,
        context: &mut ToolLoopContext<'_>,
        turn: TurnOptions<'_>,
    ) -> Result<ToolLoopResult, CoreError> {
        self.run_inner(
            provider,
            request,
            context,
            LoopOptions {
                turn,
                limits: LoopLimits::default(),
                usage_target: None,
            },
        )
        .await
    }

    pub(crate) async fn run_with_limits(
        &self,
        provider: Arc<dyn ChatProvider>,
        request: ChatRequest,
        context: &mut ToolLoopContext<'_>,
        options: LoopOptions<'_>,
    ) -> Result<ToolLoopResult, CoreError> {
        self.run_inner(provider, request, context, options).await
    }
}

fn set_status(context: &mut ToolLoopContext<'_>, status: SessionStatus) -> Result<(), CoreError> {
    context
        .store
        .set_session_status(context.session_id, status, now_ms())
        .map_err(|_| storage_error())?;
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::SessionUpdated {
            session_id: context.session_id.clone(),
            status,
        });
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn ask_mode() -> PermissionMode {
    PermissionMode::Ask
}

fn storage_error() -> CoreError {
    CoreError::Internal {
        message: "could not save the tool exchange".into(),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

pub(crate) fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput {
        message: message.into(),
    }
}

pub(crate) fn cancelled() -> CoreError {
    CoreError::Cancelled {
        message: "tool loop interrupted".into(),
    }
}
