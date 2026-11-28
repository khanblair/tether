//! The live environment description included in every session prompt.

use tether_types::PermissionMode;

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
}

impl EnvironmentReport {
    /// Renders the short environment block for the system prompt.
    #[must_use]
    pub fn render_block(&self) -> String {
        if !self.workspace_open {
            return format!(
                "Project: {}\nPlatform: Android\nTools: none. The project folder could not be opened, so this is plain chat.",
                self.project_name
            );
        }
        let mut lines = vec![
            format!("Project: {} (working folder /workspace)", self.project_name),
            "Platform: Android".to_owned(),
            format!(
                "Run: sandbox {}; Linux mode {}; CI {}",
                sandbox_label(&self.sandbox_programs),
                linux_label(self.linux),
                ci_label(self.ci)
            ),
            format!(
                "Network for Linux mode: {}",
                network_label(self.linux_network)
            ),
            format!(
                "Git: {}, remote {}, GitHub {}, identity {}",
                repository_label(&self.git),
                self.git.remote.as_deref().unwrap_or("none"),
                github_label(self.git.github_user.as_deref()),
                if self.git.identity_set {
                    "set"
                } else {
                    "not set"
                }
            ),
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
        if self.linux != LinuxState::Ready {
            lines.push("Without Linux mode you cannot run npm, pip, git on the command line, or shell pipelines. Use the git tools for git, github_api for GitHub, and web_fetch for the web, and tell the person that Linux mode is needed for the rest.".to_owned());
        } else if self.linux_network == Some(false) {
            lines.push("The project network is off, so commands that need the internet fail. Tell the person to turn on Allow network access for this project.".to_owned());
        }
        lines.join("\n")
    }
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

fn sandbox_label(programs: &[String]) -> String {
    if programs.is_empty() {
        "no packs".to_owned()
    } else {
        format!("packs: {}", programs.join(", "))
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
            git.branch.as_deref().unwrap_or("unknown")
        )
    } else {
        "no repository".to_owned()
    }
}

fn github_label(user: Option<&str>) -> String {
    user.map_or_else(
        || "not signed in".to_owned(),
        |name| format!("signed in as {name}"),
    )
}
