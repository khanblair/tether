//! UniFFI surface of the core, built as `libtether_core.so`.

mod app_paths;
mod approvals;
mod archive;
mod artifacts;
mod artifacts_text;
mod attachments;
mod backup;
mod callbacks;
mod ci;
mod commands;
mod commands_skills;
mod config;
mod connectors;
mod context;
mod drawer;
mod environment_view;
mod executors;
mod files;
mod files_bytes;
mod git;
mod git_support;
mod git_types;
mod github;
mod github_token_info;
mod google;
#[cfg(test)]
#[path = "google_tests.rs"]
mod google_tests;
mod google_views;
mod highlight;
mod knowledge;
mod logging;
mod mcp;
mod mcp_add;
mod mcp_add_secrets;
mod mcp_add_update;
#[cfg(test)]
#[path = "mcp_add_update_tests.rs"]
mod mcp_add_update_tests;
mod mcp_import;
mod mcp_import_name;
mod mcp_import_parse;
mod mcp_live;
#[cfg(test)]
#[path = "mcp_live_tests.rs"]
mod mcp_live_tests;
mod mcp_staged_env;
mod mcp_stdio;
mod mcp_types;
mod memory;
mod network;
mod notify;
mod project_location;
mod projects;
mod provider_settings;
mod quality;
mod questions;
mod resources;
mod resume;
mod review;
mod schedules;
mod schedules_views;
mod secrets;
mod session_control;
mod sessions;
mod shell;
mod skills;
mod skills_bundled;
mod skills_install;
mod skills_samples;
mod storage;
mod storage_archive;
mod storage_archive_verify;
mod storage_delete;
mod storage_machine;
mod storage_reset;
mod storage_retention;
mod storage_views;
#[cfg(target_os = "android")]
mod tls_android;
mod updater;
mod usage;
mod vault;
mod vault_archive;
mod vault_manifest;
mod vault_sync;
mod vault_views;
mod views;
mod workspace_edit;

use std::sync::Arc;

use tether_engine::Core;

pub use artifacts::{
    ArtifactRuntime, ArtifactRuntimeError, ArtifactSummaryView, ArtifactTemplateView, ArtifactView,
};
pub use artifacts_text::{ArtifactFormatView, TextArtifactView, TextVersionView};
pub use backup::{
    BackupOptionsView, BackupPreviewView, BackupProjectView, BackupRuntime, BackupRuntimeError,
    BackupSummaryView, RestoreOutcomeView, RestorePlanView, apply_pending_restore,
};
pub use callbacks::{EventSink, NetworkPlatform, NotifyPlatform, RunServicePlatform};
pub use ci::{
    CiFailureView, CiLogView, CiRunView, CiRuntime, CiRuntimeError, CiStatusView,
    WorkflowProposalView,
};
pub use commands::{CommandResolutionView, CommandRuntimeError, CommandView, SendOutcomeView};
pub use config::{ConfigIssueView, EffectiveConfigView, ProjectSkillTrustView};
pub use connectors::{
    ApprovalTargetView, BotInfoView, ConnectorActionView, ConnectorErrorKindView,
    ConnectorPendingApprovalView, ConnectorRuntime, ConnectorRuntimeError, ConnectorStatusView,
    LinkedChatView, PollResult,
};
pub use drawer::{DrawerRuntime, DrawerRuntimeError, DrawerVisibilityView};
pub use environment_view::{
    EnvironmentIssueKindView, EnvironmentIssueView, EnvironmentReportView, LinuxStateView,
};
pub use executors::{
    ExecutorAvailabilityView, ExecutorPathsView, ExecutorProgress, ExecutorRuntimeError,
    ProjectNetworkStateView, RuntimePackView,
};
pub use files::{
    DirListingView, FileEntryView, FilePreviewView, FileTextHitView, FilesRuntime,
    FilesRuntimeError,
};
pub use files_bytes::FileBytesView;
pub use git::GitRuntime;
pub use git_types::{
    CloneProgressView, GitBranchView, GitCommitView, GitDiffSpecView, GitRuntimeError,
    GitStatusView, ShallowChoiceView,
};
pub use github::{
    DeviceGrantView, GithubRepoView, GithubStatusView, GithubTokenKindView, SignInStateView,
};
pub use google::{
    DeviceCodeView, GoogleAccountView, GoogleRuntime, GoogleRuntimeError, GoogleStatusView,
    configure_google,
};
pub use highlight::{HighlightKindView, HighlightLineView, HighlightSpanView, highlight_text};
pub use logging::{LogGuard, LoggingError, init_logging};
pub use mcp::{McpRuntime, McpSecretUpdate, McpServerUpdateInput};
pub use mcp_import::{McpImportPreview, McpImportResult, McpImportServer, McpImportSlot};
pub use mcp_types::{
    McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpServerView, McpTestView, McpToolView,
    McpUrlSecretInput,
};
pub use memory::{
    MemoryActionView, MemoryResultView, MemoryRuntime, MemoryRuntimeError, MemoryTargetView,
};
pub use projects::{ProjectRuntime, ProjectRuntimeError};
pub use provider_settings::{ProviderSettings, ProviderSettingsError, ProviderStatusView};
pub use quality::{
    CommitMessageFindingView, QualityConfigView, QualityRuleView, QualityRuntime,
    QualityRuntimeError, ThresholdView,
};
pub use resources::{ResourceUsageView, app_resource_usage};
pub use review::{
    ReviewFindingView, ReviewModelView, ReviewRuntime, ReviewRuntimeError, ReviewView,
};
pub use schedules::{
    ScheduleDraftView, ScheduleRunView, ScheduleRuntime, ScheduleRuntimeError, ScheduleTaskView,
    ScheduleTemplateView,
};
pub use secrets::{SecretVault, SecretVaultError, SecretsPlatform, SecretsPlatformFailure};
pub use sessions::{
    ImageInput, SessionRunner, SessionRuntime, SessionRuntimeError, recover_interrupted_sessions,
};
pub use shell::{LinuxShellSession, LinuxShellSink};
pub use skills::{SkillDetailView, SkillView, SkillsRuntime, SkillsRuntimeError};
pub use skills_install::{
    InstalledSkillView, QuarantineFileView, QuarantineView, ScanFindingView, ScanReportView,
    ScanSeverityView, ScanVerdictView, SkillScopeView, SkillStateView, SkillUpkeepView,
    UpkeepActionView,
};
pub use skills_samples::SampleSkillView;
pub use storage::{StorageError, StorageRuntime};
pub use storage_archive::{
    ArchiveReportView, ArchiveVerifyView, NotArchivedView, RestoreArchiveReportView,
};
pub use storage_delete::{DeleteFilesView, DeleteProjectReportView};
pub use storage_machine::{LinuxUsageView, PackUsageView, RemoveReportView};
pub use storage_retention::{RetentionReportView, RetentionView};
pub use storage_views::{ProjectStorageView, PruneReportView};
pub use updater::{DownloadProgress, ReleaseView, UpdateCheckView, Updater, UpdaterError};
pub use usage::{UsageRuntime, UsageRuntimeError};
pub use vault::{
    ImportMode, VaultFolderPlatform, VaultFolderPlatformError, VaultImportReportView,
    VaultLinkView, VaultLinksView, VaultNoteView, VaultRuntime, VaultRuntimeError,
    VaultSyncReportView,
};
pub use vault_views::{VaultInvalidNoteView, VaultLintView, VaultUnresolvedLinkView};
pub use views::run::{RunHistoryView, RunOutcomeView};
pub use views::{
    ApprovalKindView, BudgetScopeView, BudgetView, CheckpointView, CitationView, CompactionView,
    ConnectionStatusView, ContextBreakdownView, ContextSectionView, CoreErrorView, CoreEventView,
    DayUsageView, ErrorKindView, ExecutorView, InterruptionView, MessagePartView, MessageView,
    ModelRefView, ModelUsageView, ModelView, NewSessionPreviewView, PendingApprovalView,
    PendingQuestionView, PermissionModeView, PermissionRuleView, PlanView, PreviewTargetView,
    ProcessStatusView, ProcessView, ProjectUsageView, ProjectView, PromptSectionView, ProviderView,
    QualityCountsView, QualityFindingRecordView, QuestionAnswerView, QuestionOptionView,
    QuestionView, ReasoningEffortView, RewindScopeView, RoleView, SessionRecordView,
    SessionStatusView, SessionUsageView, SupportView, TodoItemView, TodoStatusView,
    ToolCallStatusView, ToolResultFullView, TranscriptHitView, UsageSnapshotView, UsageSummaryView,
    UsageTotalsView, WorkspaceLocationView,
};
pub use workspace_edit::{FileTextRangeView, HunkInput, HunkLineInput, WorkspaceEditRuntimeError};

uniffi::setup_scaffolding!();

/// Returns the core version. It equals the app version.
#[must_use]
#[uniffi::export]
pub fn version() -> String {
    tether_engine::VERSION.to_owned()
}

/// The object the platform layer holds for the life of the process.
#[derive(uniffi::Object)]
pub struct TetherCore {
    core: Core,
}

#[uniffi::export]
impl TetherCore {
    /// Starts the core. `sink` receives every event, starting with `Ready`.
    #[uniffi::constructor]
    pub fn new(sink: Arc<dyn EventSink>) -> Arc<Self> {
        let core = Core::new(Arc::new(callbacks::SinkAdapter(sink)));
        Arc::new(Self { core })
    }

    /// Asks the core to emit a `Test` event. P0 uses this to prove the event path.
    pub fn emit_test_event(&self, message: String) {
        self.core.emit_test_event(message);
    }
}

#[cfg(test)]
mod storage_archive_tests;
#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod uniffi_name_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn version_matches_package_version() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
