//! Next-step advice for executor and run failures.

use std::fmt;

/// Runtime facts that can change the next step shown to the model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HintContext {
    /// Whether Linux mode is ready.
    pub linux_ready: bool,
    /// Whether the project allows Linux network access.
    pub network_allowed: bool,
    /// Whether the CI executor is configured.
    pub ci_configured: bool,
}

/// A classified executor or run failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No available executor can run the command.
    NoExecutor {
        /// Command that could not be routed.
        command: String,
    },
    /// Linux was requested but is not ready.
    LinuxNotSetUp,
    /// A sandbox runtime pack does not provide the program.
    SandboxMissingPack {
        /// Program absent from the installed packs.
        program: String,
    },
    /// CI was requested but is not configured.
    CiNotConfigured,
    /// A background command needs Linux mode.
    BackgroundNeedsLinux,
    /// Linux output indicates that network access is off.
    NetworkOff,
    /// Git command-line use needs Linux mode.
    GitNeedsLinux,
    /// A Linux Git command could not find a GitHub login.
    GitLogin,
    /// A credentialed Git command was rejected by GitHub.
    GitAuthLogin,
    /// The host-side Linux Git baseline did not verify.
    GitBaseline,
    /// The caller supplied an invalid argument or an internal value was missing.
    BadArgument,
    /// A sandbox run failed after routing.
    SandboxFailed,
    /// A Linux run failed after routing.
    LinuxFailed,
    /// A CI run failed after routing.
    CiFailed,
    /// Background process support is unavailable or stopped.
    BackgroundFailed,
    /// No specific next step exists for this error.
    NoHint,
}

/// Error kinds returned while preparing or executing the run tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunErrorKind {
    UnknownTool,
    InvalidJson,
    ArgumentsNotObject,
    UnknownArgument,
    EmptyCommand,
    InvalidExecutorArgument,
    InvalidCwdArgument,
    CwdOutsideWorkspace,
    InvalidTimeoutArgument,
    TimeoutOutOfRange,
    InvalidBackgroundArgument,
    BackgroundNeedsLinux,
    GitLogin,
    GitAuthNetworkOff,
    GitAuthBackground,
    GitAuthExecutor,
    GitAuthCommand,
    GitBaseline,
    InvalidGitAuthArgument,
    RunExecutorMissing,
    SandboxArgvNotPrepared,
    SandboxArgvInvalid,
    SandboxCommandEmpty,
    SandboxSpecFailed,
    SandboxCacheFailed,
    SandboxWorkspaceFailed,
    SandboxRunFailed,
    LinuxNotSetUp,
    LinuxFailed,
    CiNotConfigured,
    CiFailed,
    BackgroundUnavailable,
    BackgroundStopped,
    BackgroundFailed,
}

impl RunErrorKind {
    /// Every run error kind, used by the contract test.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 34] = [
        Self::UnknownTool,
        Self::InvalidJson,
        Self::ArgumentsNotObject,
        Self::UnknownArgument,
        Self::EmptyCommand,
        Self::InvalidExecutorArgument,
        Self::InvalidCwdArgument,
        Self::CwdOutsideWorkspace,
        Self::InvalidTimeoutArgument,
        Self::TimeoutOutOfRange,
        Self::InvalidBackgroundArgument,
        Self::BackgroundNeedsLinux,
        Self::GitLogin,
        Self::GitAuthNetworkOff,
        Self::GitAuthBackground,
        Self::GitAuthExecutor,
        Self::GitAuthCommand,
        Self::GitBaseline,
        Self::InvalidGitAuthArgument,
        Self::RunExecutorMissing,
        Self::SandboxArgvNotPrepared,
        Self::SandboxArgvInvalid,
        Self::SandboxCommandEmpty,
        Self::SandboxSpecFailed,
        Self::SandboxCacheFailed,
        Self::SandboxWorkspaceFailed,
        Self::SandboxRunFailed,
        Self::LinuxNotSetUp,
        Self::LinuxFailed,
        Self::CiNotConfigured,
        Self::CiFailed,
        Self::BackgroundUnavailable,
        Self::BackgroundStopped,
        Self::BackgroundFailed,
    ];
}

/// Maps one run error kind to the shared hint table.
pub(crate) fn run_failure(kind: RunErrorKind) -> Failure {
    match kind {
        RunErrorKind::UnknownTool
        | RunErrorKind::InvalidJson
        | RunErrorKind::ArgumentsNotObject
        | RunErrorKind::UnknownArgument
        | RunErrorKind::EmptyCommand
        | RunErrorKind::InvalidExecutorArgument
        | RunErrorKind::InvalidCwdArgument
        | RunErrorKind::CwdOutsideWorkspace
        | RunErrorKind::InvalidTimeoutArgument
        | RunErrorKind::TimeoutOutOfRange
        | RunErrorKind::InvalidBackgroundArgument
        | RunErrorKind::RunExecutorMissing
        | RunErrorKind::GitAuthBackground
        | RunErrorKind::GitAuthExecutor
        | RunErrorKind::GitAuthCommand
        | RunErrorKind::InvalidGitAuthArgument => Failure::BadArgument,
        RunErrorKind::GitBaseline => Failure::GitBaseline,
        RunErrorKind::BackgroundNeedsLinux => Failure::BackgroundNeedsLinux,
        RunErrorKind::GitLogin => Failure::GitLogin,
        RunErrorKind::GitAuthNetworkOff => Failure::NetworkOff,
        RunErrorKind::SandboxArgvNotPrepared
        | RunErrorKind::SandboxArgvInvalid
        | RunErrorKind::SandboxCommandEmpty
        | RunErrorKind::SandboxSpecFailed
        | RunErrorKind::SandboxCacheFailed
        | RunErrorKind::SandboxWorkspaceFailed
        | RunErrorKind::SandboxRunFailed => Failure::SandboxFailed,
        RunErrorKind::LinuxNotSetUp => Failure::LinuxNotSetUp,
        RunErrorKind::LinuxFailed => Failure::LinuxFailed,
        RunErrorKind::CiNotConfigured => Failure::CiNotConfigured,
        RunErrorKind::CiFailed => Failure::CiFailed,
        RunErrorKind::BackgroundUnavailable
        | RunErrorKind::BackgroundStopped
        | RunErrorKind::BackgroundFailed => Failure::BackgroundFailed,
    }
}

/// Returns the next action for a classified failure, or an empty string.
#[must_use]
pub fn next_step(failure: &Failure, context: HintContext) -> String {
    match failure {
        Failure::NoExecutor { .. } | Failure::LinuxNotSetUp => no_executor_advice(context),
        Failure::SandboxMissingPack { .. } => {
            "Next: use Linux mode for this program, or ask the person to install the runtime pack in Settings, Executors.".into()
        }
        Failure::CiNotConfigured => {
            "Next: ask the person to set up Linux mode in Settings, Executors.".into()
        }
        Failure::BackgroundNeedsLinux => {
            "Next: background runs need Linux mode. Ask the person to set it up, or run the command in the foreground if it ends by itself.".into()
        }
        Failure::NetworkOff => {
            "Next: the project network is off. Ask the person to turn on Allow network access for this project in Settings, Executors, then run the command again.".into()
        }
        Failure::GitLogin => {
            "Next: the git command line has no GitHub login. Use git_push for pushing, or the git tools for the rest. If you must use the command line, run the same single git command again with git_auth: true and the person will be asked.".into()
        }
        Failure::GitAuthLogin => {
            "Next: the GitHub login was rejected or has expired. Tell the person to sign in again in Settings, GitHub.".into()
        }
        Failure::GitBaseline => {
            "Next: The Linux git files changed since setup. In Settings, Executors, remove Linux mode and set it up again.".into()
        }
        Failure::GitNeedsLinux
        | Failure::BadArgument
        | Failure::SandboxFailed
        | Failure::LinuxFailed
        | Failure::CiFailed
        | Failure::BackgroundFailed
        | Failure::NoHint => String::new(),
    }
}

/// Adds the command-line Git login advice when Linux output reports an auth failure.
pub(crate) fn add_git_login_hint(output: &mut String, command: &str, git_auth: bool) {
    if !is_git_command(command) || !has_git_login_failure(output) {
        return;
    }
    output.push('\n');
    let failure = if git_auth {
        Failure::GitAuthLogin
    } else {
        Failure::GitLogin
    };
    output.push_str(&next_step(&failure, HintContext::default()));
}

fn is_git_command(command: &str) -> bool {
    let trimmed = command.trim_start();
    let Some(rest) = trimmed.strip_prefix("git") else {
        return false;
    };
    rest.is_empty() || rest.chars().next().is_some_and(char::is_whitespace)
}

fn has_git_login_failure(output: &str) -> bool {
    let output = output.to_ascii_lowercase();
    [
        "could not read username",
        "could not read password",
        "terminal prompts disabled",
        "authentication failed",
        "invalid username or password",
        "http basic: access denied",
        "the requested url returned error: 401",
        "the requested url returned error: 403",
    ]
    .iter()
    .any(|marker| output.contains(marker))
}

fn no_executor_advice(context: HintContext) -> String {
    let ci = if context.ci_configured {
        " If CI is configured, use CI."
    } else {
        ""
    };
    format!(
        "Next: ask the person to set up Linux mode in Settings, Executors.{ci} For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    )
}

/// Appends a next-step line when the classified failure has advice.
pub(crate) fn with_hint(
    message: impl Into<String>,
    failure: &Failure,
    context: HintContext,
) -> String {
    let message = message.into();
    let hint = next_step(failure, context);
    if hint.is_empty() {
        message
    } else {
        format!("{message}\n{hint}")
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&next_step(self, HintContext::default()))
    }
}
