//! Shell-aware routing for the three command executors.

use std::collections::BTreeSet;

use tether_types::Executor;

use super::hints::Failure;
mod tokenizer;
pub use tokenizer::{ShellFeature, tokenize};

/// Executor availability discovered by the platform runtime.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Availability {
    /// Program names exposed by verified runtime packs.
    pub sandbox_programs: BTreeSet<String>,
    /// Whether Linux mode has a usable PRoot and root filesystem.
    pub linux_ready: bool,
    /// Whether CI credentials and repository setup are ready.
    pub ci_ready: bool,
}

/// Inputs used by the automatic executor router.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteInput {
    /// Command text supplied by the caller.
    pub command: String,
    /// Explicit executor requested by the caller.
    pub requested: Option<Executor>,
    /// Project default from effective configuration.
    pub project_default: Option<Executor>,
    /// Current executor availability.
    pub availability: Availability,
}

/// The selected executor and the exact sandbox argv, when applicable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Executor selected for the command.
    pub executor: Executor,
    /// Parsed argv for a sandbox run.
    pub argv: Option<Vec<String>>,
    /// One-sentence explanation of the selection.
    pub reason: String,
}

/// Router errors that name the unavailable or unsupported path.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RouteError {
    /// The command is empty or exceeds the input limit.
    #[error("command must be between 1 and 2000 characters")]
    InvalidCommand,
    /// An explicit executor is not available.
    #[error("requested {executor:?} executor is unavailable: {reason}")]
    ExplicitUnavailable {
        /// Executor requested by the caller.
        executor: Executor,
        /// Why the executor is unavailable.
        reason: String,
    },
    /// No configured executor can run the command.
    #[error("no executor is available for {command}")]
    NoExecutor {
        /// Command that could not be routed.
        command: String,
    },
    /// Git commands must use the dedicated git tools.
    #[error(
        "git on the command line needs Linux mode, which is not set up. Use the git tools instead: git_status, git_diff, git_log, git_branch, git_commit, git_push, git_init, and github_repo_create."
    )]
    GitTools,
    /// The command contains a shell feature and cannot be tokenized for sandbox use.
    #[error("command uses {0}")]
    Shell(ShellFeature),
}

/// Routes commands according to explicit choice, project default, and built-ins.
#[derive(Debug, Default)]
pub struct Router;

/// Returns whether a Linux command normally needs remote network access.
#[must_use]
pub(crate) fn command_needs_network(command: &str) -> bool {
    let Ok(tokens) = tokenize(command) else {
        return false;
    };
    let Some(program) = tokens.first().map(String::as_str) else {
        return false;
    };
    let verb = tokens.get(1).map(String::as_str);
    match program {
        "curl" | "wget" => true,
        "git" => matches!(
            verb,
            Some("clone" | "fetch" | "pull" | "push" | "ls-remote")
        ),
        "apk" | "apt" | "apt-get" => {
            matches!(
                verb,
                Some("add" | "install" | "update" | "upgrade" | "fetch")
            )
        }
        "pip" | "pip3" => matches!(verb, Some("install" | "download")),
        "npm" | "npx" | "yarn" | "pnpm" => matches!(
            verb,
            Some("add" | "ci" | "exec" | "install" | "i" | "update")
        ),
        "cargo" => matches!(
            verb,
            Some("add" | "build" | "check" | "fetch" | "install" | "run" | "test")
        ),
        _ => false,
    }
}

impl Router {
    /// Selects an executor and explains the choice.
    ///
    /// # Errors
    /// Returns a clear error when the command or requested executor is unavailable.
    pub fn route(input: &RouteInput) -> Result<Route, RouteError> {
        validate_command(&input.command)?;
        if let Some(executor) = input.requested {
            return explicit_route(executor, input);
        }
        if let Some(route) = project_default_route(input) {
            return route;
        }
        builtin_route(input)
    }
}

fn project_default_route(input: &RouteInput) -> Option<Result<Route, RouteError>> {
    let executor = input.project_default?;
    if !is_available(executor, &input.availability) {
        return None;
    }
    if executor == Executor::Sandbox {
        return match sandbox_route(input, "uses the project default executor") {
            Ok(route) => Some(Ok(route)),
            Err(RouteError::GitTools) => Some(Err(RouteError::GitTools)),
            Err(_) => None,
        };
    }
    Some(Ok(route_for(
        executor,
        input,
        "uses the project default executor",
    )))
}

fn explicit_route(executor: Executor, input: &RouteInput) -> Result<Route, RouteError> {
    if executor == Executor::Sandbox {
        return sandbox_route(input, "uses the explicitly requested executor");
    }
    if is_available(executor, &input.availability) {
        return Ok(route_for(
            executor,
            input,
            "uses the explicitly requested executor",
        ));
    }
    Err(RouteError::ExplicitUnavailable {
        executor,
        reason: unavailable_reason(executor),
    })
}

fn sandbox_route(input: &RouteInput, reason: &str) -> Result<Route, RouteError> {
    if command_starts_with_git(&input.command) {
        return Err(RouteError::GitTools);
    }
    let tokens = tokenize(&input.command).map_err(|feature| RouteError::ExplicitUnavailable {
        executor: Executor::Sandbox,
        reason: format!("sandbox cannot run {feature}"),
    })?;
    let program = tokens.first().ok_or(RouteError::InvalidCommand)?;
    if !sandbox_provides(program, &input.availability.sandbox_programs) {
        return Err(RouteError::ExplicitUnavailable {
            executor: Executor::Sandbox,
            reason: format!("no verified runtime pack provides {program}"),
        });
    }
    Ok(Route {
        executor: Executor::Sandbox,
        argv: Some(sandbox_argv(
            &tokens,
            program,
            &input.availability.sandbox_programs,
        )),
        reason: reason.to_owned(),
    })
}

fn builtin_route(input: &RouteInput) -> Result<Route, RouteError> {
    let tokens = match tokenize(&input.command) {
        Ok(tokens) => tokens,
        Err(feature) => return shell_fallback(feature, input),
    };
    let Some(program) = tokens.first() else {
        return Err(RouteError::InvalidCommand);
    };
    if program == "git" {
        return git_route(input);
    }
    if is_host_tool(program) {
        return host_fallback(input, &format!("{program} requires Linux mode"));
    }
    if sandbox_provides(program, &input.availability.sandbox_programs) {
        let argv = sandbox_argv(&tokens, program, &input.availability.sandbox_programs);
        let reason = format!("{program} is provided by the installed runtime pack");
        return Ok(Route {
            executor: Executor::Sandbox,
            argv: Some(argv),
            reason,
        });
    }
    host_fallback(
        input,
        &format!("{program} is not provided by an installed sandbox pack"),
    )
}

fn is_host_tool(program: &str) -> bool {
    matches!(
        program,
        "npm"
            | "npx"
            | "yarn"
            | "pnpm"
            | "cargo"
            | "rustc"
            | "gradle"
            | "gradlew"
            | "make"
            | "cmake"
            | "gcc"
            | "g++"
            | "clang"
            | "go"
            | "pip"
            | "pip3"
            | "apk"
            | "apt"
    )
}

fn shell_fallback(feature: ShellFeature, input: &RouteInput) -> Result<Route, RouteError> {
    if command_starts_with_git(&input.command) {
        return git_route(input);
    }
    if input.availability.linux_ready {
        return Ok(route_for(
            Executor::Linux,
            input,
            &format!("uses a {feature}, which the sandbox cannot run, so Linux mode is used"),
        ));
    }
    if input.availability.ci_ready {
        return Ok(route_for(
            Executor::Ci,
            input,
            &format!("uses a {feature}, Linux mode is not set up, so CI is used"),
        ));
    }
    Err(RouteError::NoExecutor {
        command: input.command.clone(),
    })
}

fn git_route(input: &RouteInput) -> Result<Route, RouteError> {
    if input.availability.linux_ready {
        return Ok(route_for(
            Executor::Linux,
            input,
            "git on the command line runs in Linux mode",
        ));
    }
    Err(RouteError::GitTools)
}

fn host_fallback(input: &RouteInput, detail: &str) -> Result<Route, RouteError> {
    if input.availability.linux_ready {
        return Ok(route_for(
            Executor::Linux,
            input,
            &format!("{detail}, so Linux mode is used"),
        ));
    }
    if input.availability.ci_ready {
        return Ok(route_for(
            Executor::Ci,
            input,
            &format!("{detail}, Linux mode is not set up, so CI is used"),
        ));
    }
    Err(RouteError::NoExecutor {
        command: input.command.clone(),
    })
}

fn route_for(executor: Executor, input: &RouteInput, reason: &str) -> Route {
    let argv = if executor == Executor::Sandbox {
        tokenize(&input.command).ok().map(|tokens| {
            let program = tokens.first().map(String::as_str).unwrap_or_default();
            sandbox_argv(&tokens, program, &input.availability.sandbox_programs)
        })
    } else {
        None
    };
    Route {
        executor,
        argv,
        reason: reason.to_owned(),
    }
}

fn sandbox_argv(tokens: &[String], program: &str, available: &BTreeSet<String>) -> Vec<String> {
    if program == "pytest" && available.contains("python") {
        let mut argv = vec!["python".into(), "-m".into(), "pytest".into()];
        argv.extend(tokens.iter().skip(1).cloned());
        argv
    } else {
        tokens.to_vec()
    }
}

fn sandbox_provides(program: &str, available: &BTreeSet<String>) -> bool {
    available.contains(program) || (program == "pytest" && available.contains("python"))
}

fn is_available(executor: Executor, availability: &Availability) -> bool {
    match executor {
        Executor::Sandbox => !availability.sandbox_programs.is_empty(),
        Executor::Linux => availability.linux_ready,
        Executor::Ci => availability.ci_ready,
    }
}

fn unavailable_reason(executor: Executor) -> String {
    match executor {
        Executor::Sandbox => "no verified runtime pack provides the command".into(),
        Executor::Linux => "Linux mode is not set up".into(),
        Executor::Ci => "CI is not configured".into(),
    }
}

fn validate_command(command: &str) -> Result<(), RouteError> {
    if command.is_empty() || command.chars().count() > 2_000 || command.contains('\0') {
        return Err(RouteError::InvalidCommand);
    }
    if matches!(tokenize(command), Err(ShellFeature::InvalidSyntax)) {
        return Err(RouteError::InvalidCommand);
    }
    Ok(())
}

fn command_starts_with_git(command: &str) -> bool {
    let trimmed = command.trim_start();
    let Some(rest) = trimmed.strip_prefix("git") else {
        return false;
    };
    rest.is_empty()
        || rest.chars().next().is_some_and(|character| {
            character.is_whitespace() || matches!(character, '|' | '&' | ';' | '<' | '>')
        })
}

/// Classifies a route error for the shared hint table.
pub(crate) fn route_failure(error: &RouteError) -> Failure {
    match error {
        RouteError::InvalidCommand | RouteError::Shell(_) => Failure::BadArgument,
        RouteError::ExplicitUnavailable { executor, reason } => match executor {
            Executor::Linux => Failure::LinuxNotSetUp,
            Executor::Ci => Failure::CiNotConfigured,
            Executor::Sandbox => reason
                .strip_prefix("no verified runtime pack provides ")
                .map_or(Failure::BadArgument, |program| {
                    Failure::SandboxMissingPack {
                        program: program.to_owned(),
                    }
                }),
        },
        RouteError::NoExecutor { command } => Failure::NoExecutor {
            command: command.clone(),
        },
        RouteError::GitTools => Failure::GitNeedsLinux,
    }
}

#[cfg(test)]
mod tests;
