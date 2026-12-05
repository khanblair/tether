use std::fmt::Write;
use std::sync::Arc;

use serde_json::Value;
use tether_types::PermissionMode;
use tether_vcs::{DiffSpec, FileState, Repo};
use tokio_util::sync::CancellationToken;

use super::{
    CommitError, CommitGate, CommitInput, CommitOptions, CommitResult, GateFinding, GateSeverity,
    GitIdentityReader, cap_diff, optional_bool, optional_string, optional_usize, string,
};

/// Worktree changes to stage before checking a commit.
pub enum CommitStaging<'a> {
    /// Use the index as it stands.
    None,
    /// Stage all allowed changes.
    All,
    /// Stage only these paths.
    Paths(&'a [&'a str]),
}

/// Dependencies that only the local Git actions need.
pub(super) struct LocalDeps {
    /// Reads the current commit identity.
    pub(super) identity: Arc<dyn GitIdentityReader>,
    /// Commit gates checked before each commit.
    pub(super) gates: Vec<Arc<dyn CommitGate>>,
    /// Stops the action before it touches the repository.
    pub(super) cancel: CancellationToken,
    /// Permission mode used for commit-gate policy.
    pub(super) permission_mode: PermissionMode,
}

pub(super) fn init(root: &std::path::Path, payload: &Value) -> Result<String, String> {
    if root.join(".git").exists() {
        return Err("this project is already a git repository".into());
    }
    let branch = optional_string(payload, "default_branch")?.unwrap_or("main");
    Repo::init(root, branch)
        .map(|_| format!("Initialized Git repository on {branch}"))
        .map_err(|error| error.to_string())
}

pub(super) fn execute(
    root: &std::path::Path,
    name: &str,
    payload: &Value,
    deps: &LocalDeps,
) -> Result<String, String> {
    let repo = Repo::open(root).map_err(|_| super::no_repository_error())?;
    if deps.cancel.is_cancelled() {
        return Err("git operation cancelled".into());
    }
    match name {
        "git_status" => status(&repo),
        "git_diff" => diff(&repo, payload),
        "git_log" => log(&repo, payload),
        "git_branch" => branch(&repo, payload),
        "git_commit" => commit(
            &repo,
            payload,
            &*deps.identity,
            &deps.gates,
            deps.permission_mode,
        ),
        _ => Err("unknown git tool".into()),
    }
}

fn status(repo: &Repo) -> Result<String, String> {
    repo.status()
        .map(|entries| {
            entries
                .into_iter()
                .map(|entry| {
                    format!(
                        "{}{} {}",
                        state(entry.index_state),
                        state(entry.worktree_state),
                        entry.path
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .map_err(|error| error.to_string())
}

fn diff(repo: &Repo, payload: &Value) -> Result<String, String> {
    let from = optional_string(payload, "from")?;
    let to = optional_string(payload, "to")?;
    let spec = match (from, to) {
        (Some(old), Some(new)) => DiffSpec::Revisions {
            old: old.to_owned(),
            new: new.to_owned(),
        },
        (None, None) if optional_bool(payload, "staged", false)? => DiffSpec::Staged,
        (None, None) => DiffSpec::Worktree,
        _ => return Err("from and to must be supplied together".into()),
    };
    let text = repo.diff(spec).map_err(|error| error.to_string())?;
    if let Some(path) = optional_string(payload, "path")? {
        Ok(filter_diff_path(&text, path))
    } else {
        Ok(cap_diff(text))
    }
}

fn log(repo: &Repo, payload: &Value) -> Result<String, String> {
    let limit = optional_usize(payload, "limit", 10)?;
    let path = optional_string(payload, "path")?;
    repo.log(limit, path)
        .map(|commits| {
            commits
                .into_iter()
                .map(|commit| format!("{} {}", commit.id, commit.subject))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .map_err(|error| error.to_string())
}

fn branch(repo: &Repo, payload: &Value) -> Result<String, String> {
    let name = optional_string(payload, "name")?.unwrap_or("tether/work");
    let from = optional_string(payload, "from")?.unwrap_or("HEAD");
    repo.create_branch(name, from)
        .map_err(|error| error.to_string())?;
    if optional_bool(payload, "switch", true)? {
        repo.switch_branch(name)
            .map_err(|error| error.to_string())?;
    }
    Ok(format!("Created branch {name} from {from}"))
}

fn commit(
    repo: &Repo,
    payload: &Value,
    identity: &dyn GitIdentityReader,
    gates: &[Arc<dyn CommitGate>],
    permission_mode: PermissionMode,
) -> Result<String, String> {
    let message = string(payload, "message")?;
    let paths = selected_paths(payload)?;
    let staging = paths
        .as_deref()
        .map_or(CommitStaging::All, CommitStaging::Paths);
    match super::commit_with_gates(
        repo,
        &CommitOptions {
            message,
            identity,
            gates,
            permission_mode,
            staging,
        },
    ) {
        Ok(result) => Ok(commit_output(
            &result.id,
            message,
            &result.findings,
            permission_mode,
        )),
        Err(error) => Err(commit_error_output(error)),
    }
}

/// Runs the common identity, staging, gate, and commit sequence.
///
/// # Errors
/// Returns a typed error when the identity, index, gates, or repository rejects the commit.
pub fn commit_with_gates(
    repo: &Repo,
    options: &CommitOptions<'_>,
) -> Result<CommitResult, CommitError> {
    let message = options.message;
    let identity = options.identity;
    let gates = options.gates;
    let permission_mode = options.permission_mode;
    if message.trim().is_empty() {
        return Err(CommitError::EmptyMessage);
    }
    let saved = identity
        .identity()
        .map_err(CommitError::Identity)?
        .ok_or(CommitError::NoIdentity)?;
    match options.staging {
        CommitStaging::None => {}
        CommitStaging::All => repo
            .stage_all()
            .map_err(|error| CommitError::Stage(error.to_string()))?,
        CommitStaging::Paths(paths) => repo
            .stage(paths)
            .map_err(|error| CommitError::Stage(error.to_string()))?,
    }
    let input = staged_input(repo, message)?;
    let findings = gates
        .iter()
        .flat_map(|gate| gate.check(&input))
        .collect::<Vec<_>>();
    if permission_mode == PermissionMode::Auto
        && findings
            .iter()
            .any(|finding| finding.severity == GateSeverity::Block)
    {
        return Err(CommitError::Blocked(findings));
    }
    let id = repo
        .commit(message, &saved)
        .map_err(|error| CommitError::Repository(error.to_string()))?;
    Ok(CommitResult { id, findings })
}

fn staged_input(repo: &Repo, message: &str) -> Result<CommitInput, CommitError> {
    let changed_paths = repo
        .status()
        .map_err(|error| CommitError::Repository(error.to_string()))?
        .into_iter()
        .filter(|entry| entry.index_state.is_some())
        .map(|entry| entry.path)
        .collect::<Vec<_>>();
    if changed_paths.is_empty() {
        return Err(CommitError::NothingStaged);
    }
    Ok(CommitInput {
        message: message.to_owned(),
        staged_diff: repo
            .diff(DiffSpec::Staged)
            .map_err(|error| CommitError::Repository(error.to_string()))?,
        changed_paths,
    })
}

fn commit_output(
    id: &str,
    message: &str,
    findings: &[GateFinding],
    permission_mode: PermissionMode,
) -> String {
    let mut output = format!(
        "Committed {id}: {}",
        message.lines().next().unwrap_or_default()
    );
    let reported = findings.iter().filter(|finding| {
        finding.severity == GateSeverity::Warn
            || (finding.severity == GateSeverity::Block && permission_mode != PermissionMode::Auto)
    });
    let mut warnings = Vec::new();
    let mut blocks = Vec::new();
    for finding in reported {
        match finding.severity {
            GateSeverity::Warn => warnings.push(finding),
            GateSeverity::Block => blocks.push(finding),
            GateSeverity::Info => {}
        }
    }
    if !warnings.is_empty() {
        let _write_result = write!(output, "\n{}", format_findings("Warnings:", &warnings));
    }
    if !blocks.is_empty() {
        let _write_result = write!(output, "\n{}", format_findings("Findings:", &blocks));
    }
    output
}

fn selected_paths(payload: &Value) -> Result<Option<Vec<&str>>, String> {
    let Some(paths) = payload.get("paths") else {
        return Ok(None);
    };
    let paths = paths.as_array().ok_or("paths must be an array")?;
    let paths = paths
        .iter()
        .map(|path| path.as_str().ok_or("paths must contain strings"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(paths))
}

fn format_findings(prefix: &str, findings: &[&GateFinding]) -> String {
    let mut output = prefix.to_owned();
    for finding in findings {
        output.push('\n');
        output.push_str(&finding.rule_id);
        if !finding.path.is_empty() {
            let _write_result = write!(output, " {}:{}", finding.path, finding.line);
        }
        output.push_str(": ");
        output.push_str(&finding.message);
    }
    output
}

fn blocked_error(findings: &[&GateFinding]) -> String {
    let findings = findings
        .iter()
        .map(|finding| {
            serde_json::json!({
                "rule_id": finding.rule_id,
                "file": finding.path,
                "line": finding.line,
                "message": finding.message,
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({
        "error": "commit_blocked",
        "message": "Fix the blocking findings and retry the commit.",
        "findings": findings,
    })
    .to_string()
}

fn commit_error_output(error: CommitError) -> String {
    match error {
        CommitError::Blocked(findings) => {
            let blocks = findings
                .iter()
                .filter(|finding| finding.severity == GateSeverity::Block)
                .collect::<Vec<_>>();
            blocked_error(&blocks)
        }
        other => other.to_string(),
    }
}

fn filter_diff_path(text: &str, path: &str) -> String {
    let marker = format!("diff --git a/{path} b/{path}");
    let mut output = String::new();
    for chunk in text.split("diff --git ") {
        if chunk.starts_with(marker.trim_start_matches("diff --git ")) {
            output.push_str("diff --git ");
            output.push_str(chunk);
        }
    }
    cap_diff(output)
}

fn state(state: Option<FileState>) -> char {
    match state {
        None => ' ',
        Some(FileState::Added) => 'A',
        Some(FileState::Modified) => 'M',
        Some(FileState::Deleted) => 'D',
        Some(FileState::Renamed) => 'R',
        Some(FileState::Untracked) => '?',
        Some(FileState::Conflicted) => 'U',
    }
}
