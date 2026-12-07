//! Live environment data for one opened session.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::OptionalExtension;
use tether_engine::environment::{
    CiState, EnvironmentReport, EnvironmentSource, GitState, LinuxState,
};
use tether_engine::project_profile::detect as detect_project_profile;
use tether_linux::{RootfsManager, RootfsStatus};
use tether_sandbox::installed_programs;
use tether_store::Store;
use tether_store::{chat_move_folder_name, project_dir};
use tether_types::{PermissionMode, ProjectId, SessionId};

use crate::EnvironmentReportView;
use crate::git::current_project_remote;

use super::open::skill_catalog;
use super::{SessionRuntime, SessionRuntimeError};

#[uniffi::export]
impl SessionRuntime {
    /// Returns the live capabilities and missing setup for one project.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown project or `Unavailable` when the store cannot be read.
    pub fn environment_report(
        &self,
        project_id: &str,
    ) -> Result<EnvironmentReportView, SessionRuntimeError> {
        let store = self.store()?;
        let id = ProjectId::new(project_id);
        let project = store
            .load_project(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let root = project_dir(&self.files_root.join("workspaces"), &project);
        let workspace_open = root.is_dir();
        let mode = Arc::new(Mutex::new(
            project.default_mode.unwrap_or(PermissionMode::Ask),
        ));
        let source = LiveEnvironment::new(
            Path::new(&self.database_path),
            &self.files_root,
            id,
            None,
            workspace_open.then_some(root.as_path()),
            mode,
        );
        Ok(source.report().into())
    }
}

/// Reads the project and device state used by the prompt environment block.
pub(super) struct LiveEnvironment {
    database_path: PathBuf,
    files_root: PathBuf,
    project_id: ProjectId,
    session_id: Option<SessionId>,
    project_root: Option<PathBuf>,
    mode: Arc<Mutex<PermissionMode>>,
    chat: bool,
}

impl LiveEnvironment {
    /// Creates the environment for a chat. It reads no executor, Git, or CI state, because a
    /// chat has none of them.
    pub(super) fn new_chat(
        database_path: &Path,
        files_root: &Path,
        project_id: ProjectId,
        mode: Arc<Mutex<PermissionMode>>,
    ) -> Self {
        Self {
            chat: true,
            ..Self::new(database_path, files_root, project_id, None, None, mode)
        }
    }

    /// Creates a source whose reads are repeated for every report.
    #[expect(
        clippy::too_many_arguments,
        reason = "The environment constructor keeps each session input explicit."
    )]
    pub(super) fn new(
        database_path: &Path,
        files_root: &Path,
        project_id: ProjectId,
        session_id: Option<SessionId>,
        project_root: Option<&Path>,
        mode: Arc<Mutex<PermissionMode>>,
    ) -> Self {
        Self {
            database_path: database_path.to_owned(),
            files_root: files_root.to_owned(),
            project_id,
            session_id,
            project_root: project_root.map(Path::to_owned),
            mode,
            chat: false,
        }
    }
}

impl EnvironmentSource for LiveEnvironment {
    #[expect(
        clippy::too_many_lines,
        reason = "The report gathers each live environment capability in one snapshot."
    )]
    fn report(&self) -> EnvironmentReport {
        if self.chat {
            return self.chat_report();
        }
        let store = Store::open(&self.database_path).ok();
        let project_name = self.project_name(store.as_ref());
        let linux_network = store
            .as_ref()
            .and_then(|store| store.project_network_state(&self.project_id).ok().flatten());
        let (remote, identity_set) = git_settings(
            self.project_root.as_deref(),
            store.as_ref(),
            &self.project_id,
        );
        let github_user = github_user(&self.database_path);
        let git = git_state(
            self.project_root.as_deref(),
            remote,
            github_user,
            identity_set,
        );
        let skills = store.as_ref().map_or(0, |store| {
            skill_catalog(
                store,
                self.project_root.as_deref(),
                &self.files_root,
                &self.project_id,
            )
            .map_or(0, |catalog| catalog.skills.len())
        });
        let profile = self
            .project_root
            .as_deref()
            .filter(|root| root.is_dir())
            .and_then(detect_project_profile);
        let moved_chat_folder = self
            .project_root
            .as_deref()
            .and_then(|root| moved_chat_folder(root, self.session_id.as_ref()));
        EnvironmentReport {
            project_name,
            workspace_open: self.project_root.is_some(),
            sandbox_programs: sandbox_programs(&self.files_root),
            linux: linux_state(&self.files_root),
            ci: CiState::NotConfigured,
            linux_network,
            git,
            mode: self.mode.lock().map_or(PermissionMode::Ask, |mode| *mode),
            skills,
            profile,
            chat: false,
            moved_chat_folder,
        }
    }
}

impl LiveEnvironment {
    /// The saved project name, or the project id when the store cannot be read.
    fn project_name(&self, store: Option<&Store>) -> String {
        store
            .and_then(|store| store.load_project(&self.project_id).ok().flatten())
            .map_or_else(
                || self.project_id.as_str().to_owned(),
                |project| project.name,
            )
    }

    /// The chat report: the mode and skill count only, so no setup notice can name Linux mode,
    /// Git, or GitHub.
    fn chat_report(&self) -> EnvironmentReport {
        let skills = Store::open(&self.database_path).map_or(0, |store| {
            skill_catalog(&store, None, &self.files_root, &self.project_id)
                .map_or(0, |catalog| catalog.skills.len())
        });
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
            mode: self.mode.lock().map_or(PermissionMode::Ask, |mode| *mode),
            skills,
            profile: None,
            chat: true,
            moved_chat_folder: None,
        }
    }
}

fn moved_chat_folder(root: &Path, session_id: Option<&SessionId>) -> Option<String> {
    let session_id = session_id?;
    let base = chat_move_folder_name(session_id);
    if root.join(&base).is_dir() {
        return Some(base);
    }
    let prefix = format!("{base}-");
    fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let suffix = name.strip_prefix(&prefix)?.parse::<u32>().ok()?;
            if !(2..1000).contains(&suffix) || !entry.file_type().ok()?.is_dir() {
                return None;
            }
            Some(name)
        })
}

fn sandbox_programs(files_root: &Path) -> Vec<String> {
    let Some(paths) = read_executor_paths(files_root) else {
        return Vec::new();
    };
    installed_programs(&paths.packs_root).into_iter().collect()
}

fn linux_state(files_root: &Path) -> LinuxState {
    let Some(paths) = read_executor_paths(files_root) else {
        return LinuxState::NotSetUp;
    };
    let rootfs_status = RootfsManager::new(paths.linux_root).status().ok();
    if matches!(rootfs_status, Some(RootfsStatus::NeedsRepair { .. })) {
        return LinuxState::NeedsRepair;
    }
    if paths.proot_path.as_ref().is_some_and(|path| path.is_file())
        && paths
            .loader_path
            .as_ref()
            .is_some_and(|path| path.is_file())
        && matches!(rootfs_status, Some(RootfsStatus::Ready { .. }))
    {
        LinuxState::Ready
    } else {
        LinuxState::NotSetUp
    }
}

struct ExecutorPaths {
    packs_root: PathBuf,
    linux_root: PathBuf,
    proot_path: Option<PathBuf>,
    loader_path: Option<PathBuf>,
}

fn read_executor_paths(files_root: &Path) -> Option<ExecutorPaths> {
    let text = fs::read_to_string(files_root.join("executors/paths.conf")).ok()?;
    let mut packs_root = None;
    let mut linux_root = None;
    let mut proot_path = None;
    let mut loader_path = None;
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        match name {
            "packs_root" => packs_root = Some(PathBuf::from(value)),
            "linux_root" => linux_root = Some(PathBuf::from(value)),
            "proot_path" => proot_path = Some(PathBuf::from(value)),
            "loader_path" => loader_path = Some(PathBuf::from(value)),
            _ => {}
        }
    }
    Some(ExecutorPaths {
        packs_root: packs_root?,
        linux_root: linux_root?,
        proot_path,
        loader_path,
    })
}

fn git_settings(
    project_root: Option<&Path>,
    store: Option<&Store>,
    project_id: &ProjectId,
) -> (Option<String>, bool) {
    let remote = match (project_root, store) {
        (Some(root), Some(store)) => current_project_remote(store, root, project_id)
            .ok()
            .flatten()
            .and_then(|url| remote_name(&url)),
        _ => store
            .and_then(|store| store.project_remote(project_id).ok().flatten())
            .and_then(|remote| remote.remote_url)
            .and_then(|url| remote_name(&url)),
    };
    let identity_set = store
        .and_then(|store| store.git_identity().ok().flatten())
        .is_some_and(|identity| {
            !identity.name.trim().is_empty() && !identity.email.trim().is_empty()
        });
    (remote, identity_set)
}

fn git_state(
    project_root: Option<&Path>,
    remote: Option<String>,
    github_user: Option<String>,
    identity_set: bool,
) -> GitState {
    let repository = project_root.is_some_and(|root| root.join(".git").exists());
    let branch = project_root.and_then(current_branch);
    GitState {
        repository,
        branch,
        remote,
        github_user,
        identity_set,
    }
}

fn current_branch(root: &Path) -> Option<String> {
    let repo = tether_vcs::Repo::open(root).ok()?;
    let branch = repo.current_branch().ok().flatten()?;
    repo.branches()
        .ok()?
        .into_iter()
        .find(|candidate| candidate.name == branch)
        .and_then(|candidate| candidate.commit.map(|_| branch))
}

fn github_user(database_path: &Path) -> Option<String> {
    let connection = rusqlite::Connection::open(database_path).ok()?;
    connection
        .query_row(
            "SELECT login FROM github_token_info WHERE id = 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .filter(|login| !login.trim().is_empty())
}

fn remote_name(url: &str) -> Option<String> {
    if let Some(value) = url.strip_prefix("git@github.com:") {
        return owner_name(value);
    }
    let parsed = reqwest::Url::parse(url).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let path = parsed
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    owner_name(&path)
}

fn owner_name(path: &str) -> Option<String> {
    let mut parts = path.trim_end_matches('/').split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}
