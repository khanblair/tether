//! UniFFI runtime for local Git repositories and clone operations.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tether_engine::{
    CommitGate, CommitInput, GateFinding, GateSeverity, GitTools, GitToolsConfig,
    GithubClientFactory, ProcessLinterRunner, QualityCommitGate, ToolHandler, draft_commit_message,
};
use tether_quality::{ProseKind, check_prose};
use tether_secrets::{Secret, SecretRef};
use tether_store::{GitIdentity, Store, project_dir};
use tether_types::ProjectId;
use tether_vcs::{DiffSpec, HttpClient, Repo, ReqwestHttpClient};

use crate::SecretVault;
use crate::git_support::{
    RuntimeGithub, RuntimeIdentity, RuntimeRemote, RuntimeTransport, branch_view, cap_diff,
    commit_view, filter_diff_path, now_ms, repo_error, status_view, validate_identity_field,
};
use crate::git_types::{
    GitBranchView, GitCommitView, GitDiffSpecView, GitRuntimeError, GitStatusView,
    ShallowChoiceView,
};
use crate::github::{DeviceGrantState, GithubRepoView};

#[path = "git_clone.rs"]
mod git_clone;
#[path = "git_commit.rs"]
mod git_commit;
#[path = "git_remote.rs"]
mod git_remote;

pub(crate) use git_remote::current_project_remote;

/// Owns GitHub credentials, project metadata, and repository operations.
#[derive(uniffi::Object)]
pub struct GitRuntime {
    pub(crate) database_path: String,
    pub(crate) workspaces_root: String,
    pub(crate) vault: Arc<SecretVault>,
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) oauth_client_id: Mutex<Option<String>>,
    pub(crate) device_grant: Mutex<Option<DeviceGrantState>>,
    pub(crate) active_clone: Mutex<Option<Arc<tether_vcs::CancellationToken>>>,
    pub(crate) http: Mutex<Arc<dyn HttpClient>>,
}

impl GitRuntime {
    #[cfg(test)]
    pub(crate) fn set_http_for_tests(&self, http: Arc<dyn HttpClient>) {
        *self.http.lock().expect("test HTTP lock") = http;
    }

    pub(crate) fn tool_handler(
        runtime: &Arc<Self>,
        project_id: ProjectId,
        remote_url: Option<String>,
        default_branch: Option<String>,
        github_owner: Option<String>,
    ) -> Arc<dyn ToolHandler> {
        let gate_root = runtime
            .project_root(project_id.as_str())
            .unwrap_or_else(|_| PathBuf::new());
        let mode_database = runtime.database_path.clone();
        let mode_project = project_id.clone();
        let permission_mode = Arc::new(move || {
            Store::open(Path::new(&mode_database))
                .ok()
                .and_then(|store| store.list_sessions(&mode_project).ok())
                .and_then(|sessions| sessions.first().map(|session| session.mode))
                .unwrap_or(tether_types::PermissionMode::Auto)
        });
        Arc::new(GitTools::new(GitToolsConfig {
            remote_url,
            default_branch,
            identity: Arc::new(RuntimeIdentity(runtime.database_path.clone())),
            transport: Arc::new(RuntimeTransport(Arc::clone(runtime))),
            github: Arc::new(RuntimeGithub(Arc::clone(runtime))),
            github_owner,
            remote_writer: Arc::new(RuntimeRemote {
                runtime: Arc::clone(runtime),
                project_id,
            }),
            gates: commit_gates(&gate_root),
            permission_mode: Some(permission_mode),
        }))
    }
}

struct CommitProseGate;

impl CommitGate for CommitProseGate {
    fn check(&self, input: &CommitInput) -> Vec<GateFinding> {
        check_prose(&input.message, ProseKind::CommitMessage)
            .into_iter()
            .map(|finding| GateFinding {
                severity: GateSeverity::Block,
                rule_id: finding.rule_id,
                path: String::new(),
                line: finding.line,
                message: finding.message,
            })
            .collect()
    }
}

fn commit_gates(root: &Path) -> Vec<Arc<dyn CommitGate>> {
    let quality_gate = Arc::new(QualityCommitGate::new(root).with_linter(
        Arc::new(ProcessLinterRunner),
        std::time::Duration::from_secs(10),
    ));
    vec![quality_gate, Arc::new(CommitProseGate)]
}

#[uniffi::export]
impl GitRuntime {
    /// Opens the Git runtime over the app database, workspace root, and secret vault.
    ///
    /// # Errors
    /// Returns an error when the database or blocking runtime cannot start.
    #[uniffi::constructor]
    pub fn new(
        database_path: &str,
        workspaces_root: &str,
        vault: Arc<SecretVault>,
    ) -> Result<Arc<Self>, GitRuntimeError> {
        Store::open(Path::new(database_path)).map_err(|_| GitRuntimeError::Unavailable)?;
        let http = ReqwestHttpClient::new().map_err(|_| GitRuntimeError::GithubNetwork)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| GitRuntimeError::Unavailable)?;
        let runtime = Arc::new(Self {
            database_path: database_path.into(),
            workspaces_root: workspaces_root.into(),
            vault,
            runtime: Arc::new(runtime),
            oauth_client_id: Mutex::new(None),
            device_grant: Mutex::new(None),
            active_clone: Mutex::new(None),
            http: Mutex::new(Arc::new(http)),
        });
        crate::executors::register_git_credential_provider(
            Path::new(database_path),
            Arc::clone(&runtime.vault),
        );
        Ok(runtime)
    }

    /// Sets a manual Git commit identity.
    ///
    /// # Errors
    /// Returns an error when either field is empty or contains a forbidden character.
    pub fn set_git_identity(&self, name: String, email: String) -> Result<(), GitRuntimeError> {
        validate_identity_field(&name)?;
        validate_identity_field(&email)?;
        self.store()?
            .set_git_identity(&GitIdentity {
                login: None,
                name,
                email,
                source: "manual".into(),
                updated_at: now_ms(),
            })
            .map_err(|_| GitRuntimeError::Unavailable)
    }

    /// Reads repository status for one project.
    ///
    /// # Errors
    /// Returns an error when the project or repository cannot be read.
    pub fn git_status(&self, project_id: &str) -> Result<Vec<GitStatusView>, GitRuntimeError> {
        self.with_repo(project_id, |repo| {
            repo.status()
                .map(|rows| rows.into_iter().map(status_view).collect())
        })
    }

    /// Reads a bounded repository diff for one project.
    ///
    /// # Errors
    /// Returns an error when the project or revision cannot be read.
    pub fn git_diff(
        &self,
        project_id: &str,
        spec: GitDiffSpecView,
    ) -> Result<String, GitRuntimeError> {
        if spec.from.is_some() != spec.to.is_some() {
            return Err(GitRuntimeError::InvalidInput);
        }
        let path = spec.path.clone();
        let diff = self.with_repo(project_id, move |repo| match (spec.from, spec.to) {
            (Some(from), Some(to)) => repo.diff(DiffSpec::Revisions { old: from, new: to }),
            (None, None) if spec.staged => repo.diff(DiffSpec::Staged),
            (None, None) => repo.diff(DiffSpec::Worktree),
            _ => unreachable!("validated diff revisions"),
        })?;
        Ok(match path {
            Some(path) => filter_diff_path(&diff, &path),
            None => cap_diff(diff),
        })
    }

    /// Reads recent commits for one project.
    ///
    /// # Errors
    /// Returns an error when the project or history cannot be read.
    pub fn git_log(
        &self,
        project_id: &str,
        limit: u32,
    ) -> Result<Vec<GitCommitView>, GitRuntimeError> {
        if !(1..=50).contains(&limit) {
            return Err(GitRuntimeError::InvalidInput);
        }
        self.with_repo(project_id, move |repo| {
            repo.log(limit as usize, None)
                .map(|rows| rows.into_iter().map(commit_view).collect())
        })
    }

    /// Drafts a commit message using the staged diff and recent commit style.
    ///
    /// # Errors
    /// Returns an error when the project or repository cannot be read.
    pub fn draft_commit_message(&self, project_id: &str) -> Result<String, GitRuntimeError> {
        self.with_repo(project_id, |repo| {
            let diff = git_commit::draft_diff(&repo)?;
            let recent = repo
                .log(5, None)?
                .into_iter()
                .map(|commit| commit.subject)
                .collect::<Vec<_>>();
            let draft = draft_commit_message(&diff, &recent);
            Ok(safe_draft(draft))
        })
    }

    /// Commits project changes after the same quality gates as the Git tool.
    /// # Errors
    /// Returns an error when the message, identity, repository, or quality findings prevent a commit.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI owns String parameters for exported methods"
    )]
    pub fn commit_changes(
        &self,
        project_id: String,
        message: String,
    ) -> Result<String, GitRuntimeError> {
        git_commit::commit_changes(self, &project_id, &message)
    }

    /// Lists local branches for one project.
    ///
    /// # Errors
    /// Returns an error when the project or repository cannot be read.
    pub fn git_branches(&self, project_id: &str) -> Result<Vec<GitBranchView>, GitRuntimeError> {
        self.with_repo(project_id, |repo| {
            repo.branches()
                .map(|rows| rows.into_iter().map(branch_view).collect())
        })
    }

    /// Returns the current branch for one project.
    ///
    /// # Errors
    /// Returns an error when the project or repository cannot be read.
    pub fn current_branch(&self, project_id: &str) -> Result<Option<String>, GitRuntimeError> {
        self.with_repo(project_id, |repo| repo.current_branch())
    }

    /// Initializes a repository in the project folder.
    ///
    /// # Errors
    /// Returns an error when the project is absent, non-empty, or the branch is invalid.
    pub fn git_init(&self, project_id: &str, default_branch: &str) -> Result<(), GitRuntimeError> {
        let path = self.project_root(project_id)?;
        let branch = default_branch.to_owned();
        self.runtime
            .block_on(
                self.runtime
                    .spawn_blocking(move || Repo::init(path, &branch)),
            )
            .map_err(|_| GitRuntimeError::Unavailable)?
            .map(|_| ())
            .map_err(|error| repo_error(&error))
    }

    /// Lists repositories for the authenticated GitHub account.
    ///
    /// # Errors
    /// Returns an error when GitHub is not signed in or the request fails.
    pub fn list_github_repos(&self, page: u32) -> Result<Vec<GithubRepoView>, GitRuntimeError> {
        if page == 0 {
            return Err(GitRuntimeError::InvalidInput);
        }
        let client = RuntimeGithub(Arc::new(git_clone::clone_for_factory(self)?))
            .client()
            .map_err(|_| GitRuntimeError::GithubNetwork)?;
        self.runtime
            .block_on(client.list_user_repos(page, 30))
            .map(|repos| {
                repos
                    .into_iter()
                    .map(|repo| GithubRepoView {
                        clone_url: repo.clone_url,
                        default_branch: repo.default_branch,
                        private: repo.private,
                        size_kb: repo.size_kb,
                    })
                    .collect()
            })
            .map_err(|_| GitRuntimeError::GithubResponse)
    }

    /// Clones a repository into a new project workspace.
    ///
    /// # Errors
    /// Returns an error when metadata, storage, or cloning fails.
    pub fn clone_repository(
        &self,
        url: &str,
        name: Option<String>,
        shallow: ShallowChoiceView,
        progress: Arc<dyn crate::CloneProgressView>,
    ) -> Result<String, GitRuntimeError> {
        git_clone::clone_repository(self, url, name, shallow, progress)
    }

    /// Cancels the clone currently in flight, if any.
    pub fn cancel_clone(&self) {
        git_clone::cancel_clone(self);
    }
}

fn safe_draft(draft: String) -> String {
    if check_prose(&draft, ProseKind::CommitMessage).is_empty() {
        draft
    } else {
        "Change staged files".to_owned()
    }
}

#[cfg(test)]
#[path = "git_tests.rs"]
mod tests;

impl GitRuntime {
    pub(crate) fn store(&self) -> Result<Store, GitRuntimeError> {
        Store::open(Path::new(&self.database_path)).map_err(|_| GitRuntimeError::Unavailable)
    }

    fn project_root(&self, project_id: &str) -> Result<PathBuf, GitRuntimeError> {
        let project = self
            .store()?
            .load_project(&ProjectId::new(project_id.to_owned()))
            .map_err(|_| GitRuntimeError::Unavailable)?
            .ok_or(GitRuntimeError::NotFound)?;
        Ok(project_dir(Path::new(&self.workspaces_root), &project))
    }

    fn repo(&self, project_id: &str) -> Result<Repo, GitRuntimeError> {
        Repo::open(self.project_root(project_id)?).map_err(|error| repo_error(&error))
    }

    fn with_repo<T, F>(&self, project_id: &str, action: F) -> Result<T, GitRuntimeError>
    where
        T: Send + 'static,
        F: FnOnce(Repo) -> Result<T, tether_vcs::RepoError> + Send + 'static,
    {
        let repo = self.repo(project_id)?;
        self.runtime
            .block_on(self.runtime.spawn_blocking(move || action(repo)))
            .map_err(|_| GitRuntimeError::Unavailable)?
            .map_err(|error| repo_error(&error))
    }

    pub(crate) fn token(&self) -> Result<Secret, String> {
        let reference = SecretRef::new("github-oauth")
            .map_err(|_| "GitHub token reference is invalid".to_owned())?;
        self.vault
            .store
            .get(&reference)
            .map_err(|_| "GitHub token is unavailable".to_owned())?
            .ok_or_else(|| "GitHub is not signed in".to_owned())
    }

    pub(crate) fn github_client(&self) -> Result<tether_vcs::GithubClient, GitRuntimeError> {
        Ok(tether_vcs::GithubClient::new(
            self.http
                .lock()
                .map_err(|_| GitRuntimeError::Unavailable)?
                .clone(),
            self.token().map_err(|_| GitRuntimeError::NotSignedIn)?,
        ))
    }
}
