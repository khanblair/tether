use tether_engine::{
    CommitError, CommitOptions, CommitStaging, GateFinding, GateSeverity, commit_with_gates,
};
use tether_types::PermissionMode;
use tether_vcs::{DiffSpec, Repo, RepoError};

use crate::git::{GitRuntime, commit_gates};
use crate::git_support::{RuntimeIdentity, repo_error};
use crate::git_types::GitRuntimeError;

pub(crate) fn draft_diff(repo: &Repo) -> Result<String, RepoError> {
    let staged = repo
        .status()?
        .into_iter()
        .any(|entry| entry.index_state.is_some());
    repo.diff(if staged {
        DiffSpec::Staged
    } else {
        DiffSpec::Head
    })
}

pub(crate) fn commit_changes(
    runtime: &GitRuntime,
    project_id: &str,
    message: &str,
) -> Result<String, GitRuntimeError> {
    if message.trim().is_empty() {
        return Err(GitRuntimeError::EmptyMessage);
    }
    let repo = runtime.repo(project_id)?;
    let stage_all = !repo
        .status()
        .map_err(|error| repo_error(&error))?
        .into_iter()
        .any(|entry| entry.index_state.is_some());
    let identity = RuntimeIdentity(runtime.database_path.clone());
    let gates = commit_gates(repo.path());
    let result = commit_with_gates(
        &repo,
        &CommitOptions {
            message,
            identity: &identity,
            gates: &gates,
            permission_mode: PermissionMode::Auto,
            staging: if stage_all {
                CommitStaging::All
            } else {
                CommitStaging::None
            },
        },
    )
    .map_err(map_commit_error)?;
    Ok(result.id)
}

fn map_commit_error(error: CommitError) -> GitRuntimeError {
    match error {
        CommitError::EmptyMessage => GitRuntimeError::EmptyMessage,
        CommitError::NoIdentity => GitRuntimeError::NoIdentity,
        CommitError::Identity(_) => GitRuntimeError::Unavailable,
        CommitError::Stage(detail) | CommitError::Repository(detail) => {
            GitRuntimeError::Repository { detail }
        }
        CommitError::NothingStaged => GitRuntimeError::Repository {
            detail: "nothing is staged to commit".to_owned(),
        },
        CommitError::Blocked(findings) => GitRuntimeError::Blocked {
            findings: findings
                .iter()
                .filter(|finding| finding.severity == GateSeverity::Block)
                .map(format_finding)
                .collect(),
        },
    }
}

fn format_finding(finding: &GateFinding) -> String {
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
}

fn severity_name(severity: GateSeverity) -> &'static str {
    match severity {
        GateSeverity::Info => "info",
        GateSeverity::Warn => "warn",
        GateSeverity::Block => "block",
    }
}
