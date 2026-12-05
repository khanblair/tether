//! Git and GitHub tools bound to one project workspace.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tether_providers::{BoxFuture, ToolSpec};
use tether_types::PermissionMode;
use tether_types::ToolCallId;
use tether_vcs::{GithubClient, Identity, Transport};

use super::registry::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};
use tool_specs::specs;

mod args;
mod github_api;
mod local;
mod remote;
mod tool_specs;
mod validation;

pub use local::{CommitStaging, commit_with_gates};

pub(crate) use args::{
    cap_diff, no_repository_error, optional_bool, optional_string, optional_usize, require_object,
    string, target_tool,
};

#[cfg(test)]
mod github_api_tests;
#[cfg(test)]
mod local_tests;

const MAX_TEXT: usize = 20_000;
const MAX_PATH: usize = 400;

/// The severity of one commit-gate finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateSeverity {
    /// Informational finding.
    Info,
    /// A finding that is reported after a successful commit.
    Warn,
    /// A finding that prevents a commit.
    Block,
}

/// The input passed to commit gates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInput {
    /// The proposed commit message.
    pub message: String,
    /// The staged unified diff.
    pub staged_diff: String,
    /// Paths changed by the staged commit.
    pub changed_paths: Vec<String>,
}

/// One finding returned by a commit gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFinding {
    /// The finding severity.
    pub severity: GateSeverity,
    /// Stable rule identifier.
    pub rule_id: String,
    /// Repository-relative file path, when the finding belongs to a file.
    pub path: String,
    /// One-based line, or zero when no line applies.
    pub line: u32,
    /// Safe message for the model and transcript.
    pub message: String,
}

/// The result of a successful local commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitResult {
    /// The new commit id.
    pub id: String,
    /// Findings reported while checking the commit.
    pub findings: Vec<GateFinding>,
}

/// A local commit could not be completed.
#[derive(Debug, thiserror::Error)]
pub enum CommitError {
    /// The proposed message is empty.
    #[error("commit message is empty")]
    EmptyMessage,
    /// Reading the saved identity failed.
    #[error("saved Git identity could not be read: {0}")]
    Identity(String),
    /// No saved identity exists.
    #[error("Sign in to GitHub or set a name and email in Settings first")]
    NoIdentity,
    /// Staging failed.
    #[error("{0}")]
    Stage(String),
    /// No index changes are available for a commit.
    #[error("nothing is staged to commit")]
    NothingStaged,
    /// A blocking gate finding stopped the commit.
    #[error("commit blocked by quality findings")]
    Blocked(Vec<GateFinding>),
    /// Writing the commit failed.
    #[error("{0}")]
    Repository(String),
}

/// Inputs that control a shared local commit.
pub struct CommitOptions<'a> {
    /// The proposed commit message.
    pub message: &'a str,
    /// Reads the saved commit identity.
    pub identity: &'a dyn GitIdentityReader,
    /// Gates that inspect the staged commit.
    pub gates: &'a [Arc<dyn CommitGate>],
    /// Permission mode used when a gate reports a block.
    pub permission_mode: PermissionMode,
    /// Selects which worktree changes to stage after validation.
    pub staging: CommitStaging<'a>,
}

/// A synchronous check run before a commit.
pub trait CommitGate: Send + Sync {
    /// Checks a staged commit.
    fn check(&self, input: &CommitInput) -> Vec<GateFinding>;
}

/// Reads the identity used for Git commits.
pub trait GitIdentityReader: Send + Sync {
    /// Returns the saved identity, if one exists.
    ///
    /// # Errors
    /// Returns a message when the saved identity cannot be read.
    fn identity(&self) -> Result<Option<Identity>, String>;
}

/// Builds a fresh push transport for one call.
pub trait TransportFactory: Send + Sync {
    /// Creates a transport without retaining a token in the handler.
    ///
    /// # Errors
    /// Returns a message when the transport cannot be created.
    fn transport(&self) -> Result<Box<dyn Transport>, String>;
}

/// Builds a fresh GitHub client for one call.
pub trait GithubClientFactory: Send + Sync {
    /// Creates a client whose token is held only for the call.
    ///
    /// # Errors
    /// Returns a message when no token is available or the client cannot be built.
    fn client(&self) -> Result<GithubClient, String>;
}

/// Persists the remote metadata owned by the project store.
pub trait GitRemoteWriter: Send + Sync {
    /// Saves a repository URL and its default branch.
    ///
    /// # Errors
    /// Returns a message when the project metadata cannot be saved.
    fn set_remote(&self, remote_url: &str, default_branch: &str) -> Result<(), String>;
}

/// Dependencies for the Git handler.
pub struct GitToolsConfig {
    /// Saved project remote URL, if any.
    pub remote_url: Option<String>,
    /// Saved project default branch, if any.
    pub default_branch: Option<String>,
    /// Reads the current commit identity.
    pub identity: Arc<dyn GitIdentityReader>,
    /// Creates push transports.
    pub transport: Arc<dyn TransportFactory>,
    /// Creates GitHub clients.
    pub github: Arc<dyn GithubClientFactory>,
    /// Authenticated GitHub login for approval targets, if known.
    pub github_owner: Option<String>,
    /// Persists a newly created repository's remote metadata.
    pub remote_writer: Arc<dyn GitRemoteWriter>,
    /// Commit gates owned by later phases.
    pub gates: Vec<Arc<dyn CommitGate>>,
    /// Reads the active permission mode for commit-gate policy.
    pub permission_mode: Option<Arc<dyn Fn() -> PermissionMode + Send + Sync>>,
}

/// Handles local Git and GitHub actions for one project.
pub struct GitTools {
    config: GitToolsConfig,
    remote: Mutex<RemoteState>,
}

pub(super) struct RemoteState {
    pub(super) url: Option<String>,
    pub(super) default_branch: Option<String>,
}

impl GitTools {
    /// Creates a Git handler for one project.
    #[must_use]
    pub fn new(config: GitToolsConfig) -> Self {
        let remote = RemoteState {
            url: config.remote_url.clone(),
            default_branch: config.default_branch.clone(),
        };
        Self {
            config,
            remote: Mutex::new(remote),
        }
    }
}

impl ToolHandler for GitTools {
    fn specs(&self) -> Vec<ToolSpec> {
        specs()
    }

    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        let default_branch = self
            .remote
            .lock()
            .map_err(|_| "Git remote state is unavailable".to_owned())?
            .default_branch
            .clone();
        let prepared = validation::prepare(
            name,
            args_json,
            default_branch.as_deref(),
            self.config.github_owner.as_deref(),
            context.guard.root(),
        )?;
        Ok(self.add_commit_findings(prepared, context.guard.root()))
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move { self.execute_call(call, context).await })
    }
}

impl GitTools {
    fn add_commit_findings(&self, mut call: PreparedCall, root: &std::path::Path) -> PreparedCall {
        if call.tool != "git_commit" || self.config.gates.is_empty() {
            return call;
        }
        let Ok(repo) = tether_vcs::Repo::open(root) else {
            return call;
        };
        let Ok(staged_diff) = repo.diff(tether_vcs::DiffSpec::Head) else {
            return call;
        };
        let changed_paths = repo
            .status()
            .ok()
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry.index_state.is_some() || entry.worktree_state.is_some())
            .map(|entry| entry.path)
            .collect::<Vec<_>>();
        let input = CommitInput {
            message: call
                .payload
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            staged_diff,
            changed_paths,
        };
        let findings = self
            .config
            .gates
            .iter()
            .flat_map(|gate| gate.check(&input))
            .collect::<Vec<_>>();
        if !findings.is_empty() {
            call.target = format!("{}\n{}", call.target, format_findings(&findings));
        }
        call
    }
}

fn format_findings(findings: &[GateFinding]) -> String {
    findings
        .iter()
        .map(|finding| {
            let location = if finding.path.is_empty() {
                String::new()
            } else {
                format!(" {}:{}", finding.path, finding.line)
            };
            format!(
                "{}{} [{}] {}",
                finding.rule_id,
                location,
                severity_name(finding.severity),
                finding.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn severity_name(severity: GateSeverity) -> &'static str {
    match severity {
        GateSeverity::Info => "info",
        GateSeverity::Warn => "warn",
        GateSeverity::Block => "block",
    }
}

impl GitTools {
    async fn execute_call<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> Result<ToolOutput, String> {
        let root = context.guard.root().to_owned();
        let cancel = context.cancel.clone();
        match call.tool.as_str() {
            "git_init" => {
                let payload = call.payload;
                let result = tokio::task::spawn_blocking(move || local::init(&root, &payload))
                    .await
                    .map_err(|_| "git operation stopped".to_owned())??;
                Ok(ToolOutput { text: result })
            }
            "git_status" | "git_diff" | "git_log" | "git_branch" | "git_commit" => {
                let result = run_local(root, call, self.local_deps(cancel)).await?;
                Ok(ToolOutput { text: result })
            }
            "github_api" => {
                let result = github_api::execute(&call, &self.config.github, &cancel).await?;
                Ok(ToolOutput { text: result })
            }
            "git_push" | "pr_create" | "pr_status" | "github_repo_create" => {
                let (remote_url, default_branch) = self
                    .remote
                    .lock()
                    .map_err(|_| "Git remote state is unavailable".to_owned())
                    .map(|remote| (remote.url.clone(), remote.default_branch.clone()))?;
                let setup = remote::RemoteSetup {
                    root: &root,
                    remote_url: remote_url.as_deref(),
                    default_branch: default_branch.as_deref(),
                    transport: &self.config.transport,
                    github: &self.config.github,
                    remote_writer: &self.config.remote_writer,
                    remote_state: &self.remote,
                };
                let result = remote::execute(&call, &setup, &cancel).await?;
                Ok(ToolOutput { text: result })
            }
            _ => Err("unknown git tool".to_owned()),
        }
    }

    fn local_deps(&self, cancel: tokio_util::sync::CancellationToken) -> local::LocalDeps {
        let permission_mode = self
            .config
            .permission_mode
            .as_ref()
            .map_or(PermissionMode::Auto, |mode| mode());
        local::LocalDeps {
            identity: Arc::clone(&self.config.identity),
            gates: self.config.gates.clone(),
            cancel,
            permission_mode,
        }
    }
}

/// Runs a local Git action on a blocking thread.
async fn run_local(
    root: PathBuf,
    call: PreparedCall,
    deps: local::LocalDeps,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || local::execute(&root, &call.tool, &call.payload, &deps))
        .await
        .map_err(|_| "git operation stopped".to_owned())?
}

pub(crate) fn _tool_call_id(_context: &ExecuteContext<'_>) -> ToolCallId {
    ToolCallId::new("git")
}
