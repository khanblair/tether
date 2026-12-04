//! Engine types converted to FFI view types.
//!
//! Views are what the platform layer sees: ids become plain strings and every
//! type derives UniFFI. Engine types never cross the boundary.

mod approval;
mod checkpoint;
mod context;
mod error;
mod event;
mod new_session;
mod plan;
mod process;
mod project;
mod question;
pub(crate) mod run;
mod session;
mod todo;
mod types;
mod usage;

pub use approval::{ApprovalKindView, PendingApprovalView, PermissionRuleView};
pub use checkpoint::{CheckpointView, RewindScopeView};
pub use context::{CompactionView, ContextBreakdownView, ContextSectionView, InterruptionView};
pub use error::{CoreErrorView, ErrorKindView};
pub use event::{CoreEventView, QualityCountsView, QualityFindingRecordView};
pub use new_session::NewSessionPreviewView;
pub use plan::PlanView;
pub use process::ProcessView;
pub use project::{ProjectView, WorkspaceLocationView};
pub use question::{PendingQuestionView, QuestionAnswerView, QuestionOptionView, QuestionView};
pub use session::{
    ModelView, PromptSectionView, ReasoningEffortView, SessionRecordView, SessionUsageView,
    SupportView, ToolResultFullView, TranscriptHitView,
};
pub use todo::{TodoItemView, TodoStatusView};
pub use types::{
    BudgetScopeView, CitationView, ConnectionStatusView, ExecutorView, MessagePartView,
    MessageView, ModelRefView, PermissionModeView, PreviewTargetView, ProcessStatusView,
    ProviderView, RoleView, SessionStatusView, ToolCallStatusView, UsageSnapshotView,
};
pub use usage::{
    BudgetView, DayUsageView, ModelUsageView, ProjectUsageView, UsageSummaryView, UsageTotalsView,
};
