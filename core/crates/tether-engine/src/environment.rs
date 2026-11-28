//! The live environment description included in every session prompt.

use tether_types::PermissionMode;

use crate::project_profile::ProjectProfile;

#[path = "environment_text.rs"]
mod environment_text;
use environment_text::display_value;

/// The state of the local Linux mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxState {
    /// Linux mode can run commands.
    Ready,
    /// Linux mode has not been set up.
    NotSetUp,
    /// Linux mode is installed but needs repair.
    NeedsRepair,
}

/// A problem that prevents one environment capability from being used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentIssueKind {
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

/// One actionable problem in an environment report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentIssue {
    /// Stable issue category for platform mapping.
    pub kind: EnvironmentIssueKind,
    /// Short explanation shown to the person.
    pub text: String,
    /// Words that tell the person how to fix the problem.
    pub fix: String,
}

/// The state of the CI executor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiState {
    /// CI is not available in this build.
    NotConfigured,
}

/// The Git and GitHub state for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitState {
    /// Whether the project folder is a Git repository.
    pub repository: bool,
    /// The current branch, or none for a detached or unborn head.
    pub branch: Option<String>,
    /// The sanitized repository name, such as `owner/name`.
    pub remote: Option<String>,
    /// The signed-in GitHub login, when one is saved.
    pub github_user: Option<String>,
    /// Whether a usable commit identity is saved.
    pub identity_set: bool,
}

/// A truthful snapshot of the environment available to a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentReport {
    /// The display name of the active project.
    pub project_name: String,
    /// Whether the project workspace and tools are open.
    pub workspace_open: bool,
    /// Verified program names supplied by installed sandbox packs.
    pub sandbox_programs: Vec<String>,
    /// The local Linux mode state.
    pub linux: LinuxState,
    /// The CI executor state.
    pub ci: CiState,
    /// Whether Linux mode may use the project network, or none when unknown.
    pub linux_network: Option<bool>,
    /// Git, GitHub, and commit identity state.
    pub git: GitState,
    /// The permission mode for this turn.
    pub mode: PermissionMode,
    /// The number of skills visible to the session.
    pub skills: usize,
    /// The detected project stack and safe commands, when available.
    pub profile: Option<ProjectProfile>,
}

impl EnvironmentReport {
    /// Returns the report's problems in stable display order.
    #[must_use]
    pub fn issues(&self) -> Vec<EnvironmentIssue> {
        let mut issues = Vec::new();
        if let Some(value) = linux_issue(self.linux) {
            issues.push(value);
        }
        if self.linux == LinuxState::Ready && self.linux_network == Some(false) {
            issues.push(issue(
                EnvironmentIssueKind::NetworkOff,
                "The project network is off, so Linux mode commands cannot reach the internet.",
                "Settings, Executors, Allow network access.",
            ));
        }
        issues.extend(git_issues(&self.git, self.workspace_open));
        issues
    }

    /// Renders the short environment block for the system prompt.
    #[must_use]
    pub fn render_block(&self) -> String {
        if !self.workspace_open {
            return format!(
                "Project: {}\nPlatform: Android\nTools: none. The project folder could not be opened, so this is plain chat.",
                display_value(&self.project_name, 80)
            );
        }
        let mut lines = vec![
            format!(
                "Project: {} (working folder /workspace)",
                display_value(&self.project_name, 80)
            ),
            "Platform: Android".to_owned(),
            run_line(&self.sandbox_programs, self.linux, self.ci),
            format!(
                "Network for Linux mode: {}",
                network_label(self.linux_network)
            ),
            git_line(&self.git),
            format!(
                "Mode: {} ({})",
                mode_label(self.mode),
                mode_allowance(self.mode)
            ),
            format!(
                "Skills: {}. Memory and the vault slice load once when the session starts; memory changes show from the next session, so use vault_search for current notes.",
                self.skills
            ),
        ];
        append_linux_lines(
            &mut lines,
            self.linux,
            self.linux_network,
            self.profile.as_ref(),
        );
        lines.join("\n")
    }
}

fn issue(kind: EnvironmentIssueKind, text: &str, fix: &str) -> EnvironmentIssue {
    EnvironmentIssue {
        kind,
        text: text.to_owned(),
        fix: fix.to_owned(),
    }
}

fn linux_issue(state: LinuxState) -> Option<EnvironmentIssue> {
    match state {
        LinuxState::NotSetUp => Some(issue(
            EnvironmentIssueKind::LinuxNotSetUp,
            "Linux mode is not set up.",
            "Settings, Executors, Linux mode, Install.",
        )),
        LinuxState::NeedsRepair => Some(issue(
            EnvironmentIssueKind::LinuxNeedsRepair,
            "Linux mode needs repair.",
            "Settings, Executors, Linux mode, Repair.",
        )),
        LinuxState::Ready => None,
    }
}

fn git_issues(git: &GitState, workspace_open: bool) -> Vec<EnvironmentIssue> {
    let mut issues = Vec::new();
    if git.github_user.is_none() {
        issues.push(issue(
            EnvironmentIssueKind::GitHubSignedOut,
            "Not signed in to GitHub.",
            "Settings, GitHub, Sign in.",
        ));
    }
    if !git.identity_set {
        issues.push(issue(
            EnvironmentIssueKind::IdentityNotSet,
            "No git identity is saved, so commits in Linux mode have no author.",
            "Settings, GitHub, Edit Git identity.",
        ));
    }
    if !git.repository {
        issues.push(issue(
            EnvironmentIssueKind::NoRepository,
            "This project is not a git repository yet.",
            "Ask the agent to run git_init, or clone a repository.",
        ));
    }
    if !workspace_open {
        issues.push(issue(
            EnvironmentIssueKind::WorkspaceUnavailable,
            "The project folder could not be opened, so the agent has no tools.",
            "Check the project folder in Projects.",
        ));
    }
    issues
}

/// Supplies a fresh environment report to a session actor.
pub trait EnvironmentSource: Send + Sync {
    /// Reads the current environment state.
    fn report(&self) -> EnvironmentReport;
}

/// An empty source used by tests and sessions without platform tools.
#[derive(Debug, Default)]
pub struct NoEnvironment;

impl EnvironmentSource for NoEnvironment {
    fn report(&self) -> EnvironmentReport {
        EnvironmentReport {
            project_name: String::new(),
            workspace_open: false,
            sandbox_programs: Vec::new(),
            linux: LinuxState::NotSetUp,
            ci: CiState::NotConfigured,
            linux_network: None,
            git: GitState {
                repository: false,
                branch: None,
                remote: None,
                github_user: None,
                identity_set: false,
            },
            mode: PermissionMode::Ask,
            skills: 0,
            profile: None,
        }
    }
}

pub(crate) const fn mode_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "Plan",
        PermissionMode::Ask => "Ask",
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Auto => "Automatic",
        PermissionMode::Bypass => "fully automatic",
    }
}

pub(crate) const fn mode_allowance(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "read-only investigation; do not edit files or run commands",
        PermissionMode::Ask => "auto-allows reads; other actions ask the user",
        PermissionMode::AcceptEdits => "auto-allows file edits; other actions ask the user",
        PermissionMode::Auto => {
            "auto-allows sandbox runs and file edits; other actions ask the user"
        }
        PermissionMode::Bypass => {
            "auto-allows actions except force pushes; other exceptions ask the user"
        }
    }
}

fn run_line(programs: &[String], linux: LinuxState, ci: CiState) -> String {
    format!(
        "Run: sandbox {}; Linux mode {}; CI {}",
        sandbox_label(programs),
        linux_label(linux),
        ci_label(ci)
    )
}

fn git_line(git: &GitState) -> String {
    let remote = git
        .remote
        .as_deref()
        .map_or_else(|| "none".to_owned(), |remote| display_value(remote, 200));
    let identity = if git.identity_set { "set" } else { "not set" };
    format!(
        "Git: {}, remote {remote}, GitHub {}, identity {identity}",
        repository_label(git),
        github_label(git.github_user.as_deref()),
    )
}

fn sandbox_label(programs: &[String]) -> String {
    if programs.is_empty() {
        "no packs".to_owned()
    } else {
        format!(
            "packs: {}",
            programs
                .iter()
                .map(|program| display_value(program, 100))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

const fn linux_label(state: LinuxState) -> &'static str {
    match state {
        LinuxState::Ready => "ready",
        LinuxState::NotSetUp => "not set up",
        LinuxState::NeedsRepair => "needs repair",
    }
}

const fn ci_label(state: CiState) -> &'static str {
    match state {
        CiState::NotConfigured => "not configured",
    }
}

const fn network_label(network: Option<bool>) -> &'static str {
    match network {
        Some(true) => "on",
        Some(false) => "off",
        None => "unknown",
    }
}

fn repository_label(git: &GitState) -> String {
    if git.repository {
        format!(
            "repository yes, branch {}",
            git.branch
                .as_deref()
                .map_or_else(|| "unknown".to_owned(), |branch| display_value(branch, 100))
        )
    } else {
        "no repository".to_owned()
    }
}

fn github_label(user: Option<&str>) -> String {
    user.map_or_else(
        || "not signed in".to_owned(),
        |name| format!("signed in as {}", display_value(name, 100)),
    )
}

fn append_linux_lines(
    lines: &mut Vec<String>,
    linux: LinuxState,
    network: Option<bool>,
    profile: Option<&ProjectProfile>,
) {
    if linux != LinuxState::Ready {
        lines.push("Without Linux mode you cannot run npm, pip, git on the command line, or shell pipelines. Use the git tools for git, github_api for GitHub, and web_fetch for the web, and tell the person that Linux mode is needed for the rest.".to_owned());
        return;
    }
    if let Some(profile) = profile {
        lines.push(project_type_line(profile));
        if !profile.commands.is_empty() {
            lines.push(format!(
                "Commands: {}.",
                profile
                    .commands
                    .iter()
                    .map(|command| display_value(command, 100))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    if network == Some(false) {
        lines.push("The project network is off, so commands that need the internet fail. Tell the person to turn on Allow network access for this project.".to_owned());
    }
}

fn project_type_line(profile: &ProjectProfile) -> String {
    let stacks = profile
        .stacks
        .iter()
        .map(|stack| display_value(stack, 100))
        .collect::<Vec<_>>()
        .join(", ");
    let package_manager = profile.commands.iter().find_map(|command| {
        command
            .split_once(' ')
            .map(|(program, _)| program)
            .filter(|program| matches!(*program, "npm" | "pnpm" | "bun" | "yarn"))
    });
    match package_manager {
        Some(manager) if profile.stacks.iter().any(|stack| stack == "Node") => {
            format!("Project type: {stacks} ({}).", display_value(manager, 100))
        }
        _ => format!("Project type: {stacks}."),
    }
}
