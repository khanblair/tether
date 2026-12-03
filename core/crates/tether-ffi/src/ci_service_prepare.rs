//! Preparation for a CI run: clean repository, GitHub remote, and workflow check.

use super::super::CiRuntime;
use super::failed;
use std::path::{Path, PathBuf};
use tether_ci::{propose_workflow, workflow_is_current};
use tether_engine::executors::{CiRunRequest, ExecutorError};
use tether_vcs::{Repo, parse_github_url};

pub(super) struct PreparedRun {
    pub(super) root: PathBuf,
    pub(super) repo: Repo,
    pub(super) branch: String,
    pub(super) remote_url: String,
    pub(super) owner: String,
    pub(super) repo_name: String,
}
pub(super) fn prepare_run(
    runtime: &CiRuntime,
    request: &CiRunRequest,
) -> Result<PreparedRun, ExecutorError> {
    let project = runtime
        .project(&request.project_id)
        .map_err(|error| failed(error.to_string()))?;
    let root = runtime.root(&project);
    let (repo, branch) = clean_repo(&root)?;
    let remote_url = github_remote(runtime, &project)?;
    let (owner, repo_name) = parse_github_url(&remote_url)
        .ok_or_else(|| failed("project does not have a GitHub remote"))?;
    runtime.token().map_err(|error| failed(error.to_string()))?;
    ensure_workflow(runtime, &project)?;
    Ok(PreparedRun {
        root,
        repo,
        branch,
        remote_url,
        owner,
        repo_name,
    })
}
fn clean_repo(root: &Path) -> Result<(Repo, String), ExecutorError> {
    let repo = Repo::open(root).map_err(|error| failed(error.to_string()))?;
    if !repo
        .status()
        .map_err(|error| failed(error.to_string()))?
        .is_empty()
    {
        return Err(failed("Commit your changes first"));
    }
    let branch = repo
        .current_branch()
        .map_err(|error| failed(error.to_string()))?
        .ok_or_else(|| failed("current branch is unavailable"))?;
    Ok((repo, branch))
}
fn github_remote(
    runtime: &CiRuntime,
    project: &tether_store::ProjectRecord,
) -> Result<String, ExecutorError> {
    let store = runtime.store().map_err(|error| failed(error.to_string()))?;
    crate::git::current_project_remote(&store, &runtime.root(project), &project.id)
        .map_err(|_| failed("project does not have a GitHub remote"))?
        .ok_or_else(|| failed("project does not have a GitHub remote"))
}
fn ensure_workflow(
    runtime: &CiRuntime,
    project: &tether_store::ProjectRecord,
) -> Result<(), ExecutorError> {
    let workflow = runtime.workflow_content(project);
    if workflow_is_current(workflow.as_deref()) {
        return Ok(());
    }
    let proposal = propose_workflow(workflow.as_deref())
        .ok_or_else(|| failed("workflow proposal unavailable"))?;
    Err(failed(format!(
        "Workflow is missing or outdated. Add it with write_file, commit it, and call ci_run again.\n{}",
        proposal.content
    )))
}
