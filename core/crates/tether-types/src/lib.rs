//! Shared types: ids, messages, tool calls, events, permissions, errors.
//!
//! These are the engine's own types. They carry no UniFFI code; `tether-ffi`
//! turns the ones the UI sees into view types.

mod ci;
mod error;
mod event;
mod ids;
mod message;
mod model;
mod plan;
mod session;
mod text;
mod todo;
mod usage;

pub use ci::CiJob;
pub use error::CoreError;
pub use event::{
    ApprovalKind, BudgetScope, CoreEvent, PreviewTarget, ProcessStatus, QualityCounts,
    QualityFindingRecord, QualitySeverity, QuestionItem, QuestionOption,
};
pub use ids::{MessageId, ProjectId, SessionId, ToolCallId};
pub use message::{Citation, Message, MessagePart, Role};
pub use model::{ModelCaps, ModelInfo, ModelPrice, PriceSource, ReasoningEffort, Support};
pub use plan::Plan;
pub use session::{
    ConnectionStatus, Executor, ModelRef, NewRule, PermissionMode, PermissionRule, Provider,
    SessionStatus, ToolCallStatus,
};
pub use text::UnknownValue;
pub use todo::{TodoItem, TodoStatus};
pub use usage::UsageSnapshot;
