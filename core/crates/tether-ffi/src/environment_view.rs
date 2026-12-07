//! UniFFI records for the live agent readiness report.

use tether_engine::environment::{EnvironmentIssueKind, EnvironmentReport, LinuxState};
use tether_types::PermissionMode;

/// Linux mode state shown by the readiness screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LinuxStateView {
    /// Linux mode is not installed.
    NotSetUp,
    /// Linux mode can run commands.
    Ready,
    /// Linux mode needs repair.
    NeedsRepair,
}

impl From<LinuxState> for LinuxStateView {
    fn from(value: LinuxState) -> Self {
        match value {
            LinuxState::NotSetUp => Self::NotSetUp,
            LinuxState::Ready => Self::Ready,
            LinuxState::NeedsRepair => Self::NeedsRepair,
        }
    }
}

/// Stable issue categories shown by the readiness screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EnvironmentIssueKindView {
    /// Linux mode has not been installed.
    LinuxNotSetUp,
    /// Linux mode needs repair.
    LinuxNeedsRepair,
    /// Linux mode cannot use the project network.
    NetworkOff,
    /// No GitHub account is saved.
    GitHubSignedOut,
    /// No commit identity is saved.
    IdentityNotSet,
    /// The workspace is not a Git repository.
    NoRepository,
    /// The project workspace could not be opened.
    WorkspaceUnavailable,
}

impl From<EnvironmentIssueKind> for EnvironmentIssueKindView {
    fn from(value: EnvironmentIssueKind) -> Self {
        match value {
            EnvironmentIssueKind::LinuxNotSetUp => Self::LinuxNotSetUp,
            EnvironmentIssueKind::LinuxNeedsRepair => Self::LinuxNeedsRepair,
            EnvironmentIssueKind::NetworkOff => Self::NetworkOff,
            EnvironmentIssueKind::GitHubSignedOut => Self::GitHubSignedOut,
            EnvironmentIssueKind::IdentityNotSet => Self::IdentityNotSet,
            EnvironmentIssueKind::NoRepository => Self::NoRepository,
            EnvironmentIssueKind::WorkspaceUnavailable => Self::WorkspaceUnavailable,
        }
    }
}

/// One readiness issue and the words needed to fix it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EnvironmentIssueView {
    /// Stable issue category.
    pub kind: EnvironmentIssueKindView,
    /// Short explanation.
    pub text: String,
    /// Suggested fix.
    pub fix: String,
}

/// The live capabilities and missing setup for one project.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EnvironmentReportView {
    /// Display name of the project.
    pub project_name: String,
    /// Whether the project folder resolved.
    pub workspace_open: bool,
    /// Programs supplied by installed sandbox packs.
    pub sandbox_programs: Vec<String>,
    /// Linux mode state.
    pub linux: LinuxStateView,
    /// Linux project network switch.
    pub linux_network: Option<bool>,
    /// Whether the workspace is a Git repository.
    pub repository: bool,
    /// Current branch, when available.
    pub branch: Option<String>,
    /// Sanitized remote name, when available.
    pub remote: Option<String>,
    /// Signed-in GitHub login, when available.
    pub github_user: Option<String>,
    /// Whether a usable commit identity is saved.
    pub identity_set: bool,
    /// Permission mode label.
    pub mode: String,
    /// Number of visible skills.
    pub skills: u32,
    /// Actionable missing setup.
    pub issues: Vec<EnvironmentIssueView>,
}

impl From<EnvironmentReport> for EnvironmentReportView {
    fn from(report: EnvironmentReport) -> Self {
        let issues = report
            .issues()
            .into_iter()
            .map(|issue| EnvironmentIssueView {
                kind: issue.kind.into(),
                text: issue.text,
                fix: issue.fix,
            })
            .collect();
        Self {
            project_name: report.project_name,
            workspace_open: report.workspace_open,
            sandbox_programs: report.sandbox_programs,
            linux: report.linux.into(),
            linux_network: report.linux_network,
            repository: report.git.repository,
            branch: report.git.branch,
            remote: report.git.remote,
            github_user: report.git.github_user,
            identity_set: report.git.identity_set,
            mode: mode_label(report.mode).to_owned(),
            skills: u32::try_from(report.skills).unwrap_or(u32::MAX),
            issues,
        }
    }
}

fn mode_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "Plan",
        PermissionMode::Ask => "Ask",
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Auto => "Automatic",
        PermissionMode::Bypass => "fully automatic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tether_engine::environment::{CiState, GitState};

    fn report() -> EnvironmentReport {
        EnvironmentReport {
            project_name: "Demo".into(),
            workspace_open: false,
            sandbox_programs: vec!["node".into()],
            linux: LinuxState::NeedsRepair,
            ci: CiState::NotConfigured,
            linux_network: Some(false),
            git: GitState {
                repository: false,
                branch: None,
                remote: None,
                github_user: None,
                identity_set: false,
            },
            mode: PermissionMode::Auto,
            skills: 3,
            profile: None,
            chat: false,
            moved_chat_folder: None,
        }
    }

    #[test]
    fn maps_every_issue_kind() {
        let kinds = [
            EnvironmentIssueKind::LinuxNotSetUp,
            EnvironmentIssueKind::LinuxNeedsRepair,
            EnvironmentIssueKind::NetworkOff,
            EnvironmentIssueKind::GitHubSignedOut,
            EnvironmentIssueKind::IdentityNotSet,
            EnvironmentIssueKind::NoRepository,
            EnvironmentIssueKind::WorkspaceUnavailable,
        ];
        for kind in kinds {
            let mapped: EnvironmentIssueKindView = kind.into();
            assert!(matches!(
                (kind, mapped),
                (
                    EnvironmentIssueKind::LinuxNotSetUp,
                    EnvironmentIssueKindView::LinuxNotSetUp
                ) | (
                    EnvironmentIssueKind::LinuxNeedsRepair,
                    EnvironmentIssueKindView::LinuxNeedsRepair
                ) | (
                    EnvironmentIssueKind::NetworkOff,
                    EnvironmentIssueKindView::NetworkOff
                ) | (
                    EnvironmentIssueKind::GitHubSignedOut,
                    EnvironmentIssueKindView::GitHubSignedOut
                ) | (
                    EnvironmentIssueKind::IdentityNotSet,
                    EnvironmentIssueKindView::IdentityNotSet
                ) | (
                    EnvironmentIssueKind::NoRepository,
                    EnvironmentIssueKindView::NoRepository
                ) | (
                    EnvironmentIssueKind::WorkspaceUnavailable,
                    EnvironmentIssueKindView::WorkspaceUnavailable
                )
            ));
        }
    }

    #[test]
    fn maps_report_fields_and_issues() {
        let view = EnvironmentReportView::from(report());
        assert_eq!(view.project_name, "Demo");
        assert_eq!(view.linux, LinuxStateView::NeedsRepair);
        assert_eq!(view.mode, "Automatic");
        assert_eq!(view.skills, 3);
        assert_eq!(view.issues.len(), 5);
    }
}
