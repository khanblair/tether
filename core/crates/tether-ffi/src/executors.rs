//! UniFFI configuration for local command executors.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use tether_engine::config;
use tether_engine::executors::{
    CiExecutor, GitCredentialProvider, LinuxRunners, LinuxRunnersProvider, NotConfigured, RunTools,
};
use tether_linux::{LinuxRunner, NetworkPolicy, ProotConfig, RootfsManager, RootfsStatus};
use tether_sandbox::installed_programs;
use tether_secrets::{Secret, SecretRef};
use tether_store::{Store, project_dir};
use tether_types::{ProjectId, SessionId};
use tether_vcs::Identity;

use crate::SecretVault;
use crate::{LinuxShellSession, LinuxShellSink, SessionRuntime};

static GIT_CREDENTIAL_PROVIDERS: OnceLock<Mutex<HashMap<PathBuf, Arc<dyn GitCredentialProvider>>>> =
    OnceLock::new();

struct VaultGitCredentialProvider {
    vault: Arc<SecretVault>,
}

impl GitCredentialProvider for VaultGitCredentialProvider {
    fn has_token(&self) -> bool {
        self.vault.has("github-oauth").unwrap_or(false)
    }

    fn token(&self) -> Result<Secret, String> {
        self.vault
            .store
            .get(
                &SecretRef::new("github-oauth")
                    .map_err(|_| "GitHub token is unavailable".to_owned())?,
            )
            .map_err(|_| "GitHub token is unavailable".to_owned())?
            .ok_or_else(|| "GitHub is not signed in".to_owned())
    }
}

pub(crate) fn register_git_credential_provider(database_path: &Path, vault: Arc<SecretVault>) {
    let providers = GIT_CREDENTIAL_PROVIDERS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut providers) = providers.lock() {
        providers.insert(
            database_path.to_owned(),
            Arc::new(VaultGitCredentialProvider { vault }),
        );
    }
}

fn git_credential_provider(database_path: &Path) -> Option<Arc<dyn GitCredentialProvider>> {
    GIT_CREDENTIAL_PROVIDERS
        .get()
        .and_then(|providers| providers.lock().ok()?.get(database_path).cloned())
}

#[path = "executors_download.rs"]
mod downloads;
pub use downloads::{ExecutorProgress, RuntimePackView};

#[path = "executors_paths.rs"]
mod paths;
use paths::{ExecutorPaths, files_root, read_paths, validate_paths};

/// Platform paths and verifying keys for the local executors.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ExecutorPathsView {
    /// Folder containing installed runtime packs.
    pub packs_root: String,
    /// Private Linux mode folder.
    pub linux_root: String,
    /// Absolute PRoot executable path.
    pub proot_path: Option<String>,
    /// Absolute PRoot loader path.
    pub proot_loader_path: Option<String>,
    /// Hex Ed25519 key for runtime packs.
    pub pack_verifying_key_hex: Option<String>,
    /// Hex Ed25519 key for the Linux root filesystem.
    pub rootfs_verifying_key_hex: Option<String>,
}

/// Current executor readiness shown by the platform.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ExecutorAvailabilityView {
    /// Verified sandbox program names.
    pub sandbox_programs: Vec<String>,
    /// Whether Linux mode has PRoot, its loader, and a ready root filesystem.
    pub linux_ready: bool,
    /// Whether CI has been configured.
    pub ci_ready: bool,
}

/// Errors from executor configuration and project network settings.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ExecutorRuntimeError {
    /// A path or key setting was invalid.
    #[error("invalid executor configuration")]
    InvalidConfiguration,
    /// The database or local configuration could not be read or written.
    #[error("executor configuration unavailable")]
    Unavailable,
    /// The download did not pass its signature or content check.
    #[error("the download did not pass its signature check")]
    VerificationFailed,
    /// A setup or install did not finish. `reason` is a short, safe description.
    #[error("setup failed: {reason}")]
    SetupFailed {
        /// What failed, in a sentence. It can include the end of the package installer's output,
        /// which names package repositories but never a token or file contents.
        reason: String,
    },
    /// The requested project does not exist.
    #[error("project not found")]
    ProjectNotFound,
    /// Linux mode is not installed or cannot be used yet.
    #[error("Linux mode is not ready")]
    LinuxNotReady,
    /// One interactive Linux shell is already open for this executor runtime.
    #[error("a Linux shell is already open")]
    LinuxShellAlreadyOpen,
}

#[uniffi::export]
impl SessionRuntime {
    /// Stores platform executor paths for later session opens.
    ///
    /// # Errors
    /// Returns an error when a supplied path is unsafe, relative, or incomplete.
    pub fn configure_executors(
        &self,
        paths: ExecutorPathsView,
    ) -> Result<(), ExecutorRuntimeError> {
        validate_paths(&paths)?;
        let config = self.files_root.join("executors");
        fs::create_dir_all(&config).map_err(|_| ExecutorRuntimeError::Unavailable)?;
        let mut lines = vec![
            format!("packs_root={}", paths.packs_root),
            format!("linux_root={}", paths.linux_root),
        ];
        if let Some(path) = paths.proot_path {
            lines.push(format!("proot_path={path}"));
        }
        if let Some(path) = paths.proot_loader_path {
            lines.push(format!("loader_path={path}"));
        }
        if let Some(key) = paths.pack_verifying_key_hex {
            lines.push(format!("pack_key={key}"));
        }
        if let Some(key) = paths.rootfs_verifying_key_hex {
            lines.push(format!("rootfs_key={key}"));
        }
        fs::write(config.join("paths.conf"), lines.join("\n"))
            .map_err(|_| ExecutorRuntimeError::Unavailable)
    }

    /// Reads verified pack names and local Linux readiness.
    ///
    /// # Errors
    /// Returns an error when local executor configuration cannot be read.
    pub fn executor_availability(&self) -> Result<ExecutorAvailabilityView, ExecutorRuntimeError> {
        let paths = read_paths(&self.files_root)?;
        let sandbox_programs = installed_programs(&paths.packs_root).into_iter().collect();
        let linux_ready = paths
            .proot_path
            .as_ref()
            .is_some_and(|path| Path::new(path).is_file())
            && paths.loader_path.is_file()
            && matches!(
                RootfsManager::new(paths.linux_root).status(),
                Ok(RootfsStatus::Ready { .. })
            );
        let ci_ready = ci_executor().is_configured();
        Ok(ExecutorAvailabilityView {
            sandbox_programs,
            linux_ready,
            ci_ready,
        })
    }

    /// Enables or disables network access for one project.
    ///
    /// # Errors
    /// Returns an error when the project or database is unavailable.
    pub fn set_project_network(
        &self,
        project_id: String,
        allowed: bool,
    ) -> Result<(), ExecutorRuntimeError> {
        self.store()
            .map_err(|_| ExecutorRuntimeError::Unavailable)?
            .set_project_network(&ProjectId::new(project_id), allowed, now_ms()?)
            .map_err(|error| match error {
                tether_store::StoreError::MissingProject => ExecutorRuntimeError::ProjectNotFound,
                _ => ExecutorRuntimeError::Unavailable,
            })
    }

    /// Reads one project's network access setting. It is off by default.
    ///
    /// # Errors
    /// Returns an error when the project or database is unavailable.
    pub fn project_network(&self, project_id: String) -> Result<bool, ExecutorRuntimeError> {
        self.store()
            .map_err(|_| ExecutorRuntimeError::Unavailable)?
            .project_network(&ProjectId::new(project_id))
            .map_err(|error| match error {
                tether_store::StoreError::MissingProject => ExecutorRuntimeError::ProjectNotFound,
                _ => ExecutorRuntimeError::Unavailable,
            })
    }

    /// Opens one interactive shell in the Alpine guest.
    ///
    /// When `project_id` is present, its workspace is mounted at `/workspace` and its saved
    /// network policy is used. Output and exit callbacks run on a Rust reader thread.
    ///
    /// # Errors
    /// Returns an error when Linux is not ready, the project is missing, or a shell is open.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI transfers the optional project id as an owned value"
    )]
    pub fn open_linux_shell(
        &self,
        project_id: Option<String>,
        rows: u16,
        cols: u16,
        sink: Arc<dyn LinuxShellSink>,
    ) -> Result<Arc<LinuxShellSession>, ExecutorRuntimeError> {
        let paths = read_paths(&self.files_root)?;
        let (workspace, network) = self.linux_shell_project(project_id.as_deref())?;
        let config = linux_shell_config(&paths, workspace, network)?;
        let lease = self.linux_shell_slot.acquire()?;
        LinuxShellSession::open(&config, rows, cols, sink, lease)
    }
}

impl SessionRuntime {
    fn linux_shell_project(
        &self,
        project_id: Option<&str>,
    ) -> Result<(Option<PathBuf>, NetworkPolicy), ExecutorRuntimeError> {
        let Some(project_id) = project_id else {
            return Ok((None, NetworkPolicy::Off));
        };
        let store = self
            .store()
            .map_err(|_| ExecutorRuntimeError::Unavailable)?;
        let id = ProjectId::new(project_id);
        let project = store
            .load_project(&id)
            .map_err(|_| ExecutorRuntimeError::Unavailable)?
            .ok_or(ExecutorRuntimeError::ProjectNotFound)?;
        let workspace = project_dir(&self.files_root.join("workspaces"), &project);
        let network = if store
            .project_network(&id)
            .map_err(|_| ExecutorRuntimeError::Unavailable)?
        {
            NetworkPolicy::On
        } else {
            NetworkPolicy::Off
        };
        Ok((Some(workspace), network))
    }
}

/// Returns the CI seam used by session tool wiring.
pub(crate) fn ci_executor() -> Arc<dyn CiExecutor> {
    Arc::new(NotConfigured)
}

/// Builds the run handler for one project workspace.
pub(crate) fn session_run_tools(
    database_path: &Path,
    project_root: &Path,
    project_id: &ProjectId,
) -> Result<RunTools, String> {
    let files_root = files_root(database_path);
    let database = database_path.to_owned();
    let project = project_id.clone();
    let network = Arc::new(move |_session: &SessionId| {
        Store::open(&database)
            .and_then(|store| store.project_network(&project))
            .unwrap_or(false)
    });
    let project_default = project_default(database_path, project_root, project_id);
    let remote_project = project_id.clone();
    let identity_database = database_path.to_owned();
    let identity_provider = Arc::new(move || {
        Store::open(&identity_database)
            .ok()
            .and_then(|store| store.git_identity().ok().flatten())
            .map(|identity| Identity {
                name: identity.name,
                email: identity.email,
            })
    });
    let linux_provider = live_linux_provider(&files_root, project_root);
    let baseline_root = files_root.clone();
    let git_baseline = Arc::new(move || {
        let paths =
            read_paths(&baseline_root).map_err(|_| String::from("Linux paths are unavailable"))?;
        tether_linux::verify_or_create(&paths.linux_root).map_err(|error| error.to_string())
    });
    let packs_root = read_paths(&files_root)
        .map_or_else(|_| files_root.join("runtimes"), |paths| paths.packs_root);
    RunTools::new(packs_root).map(|tools| {
        let tools = tools
            .with_linux_provider(linux_provider, ci_executor(), project_default, network)
            .with_git_identity(identity_provider)
            .with_git_baseline(git_baseline)
            .with_project_id(Arc::new(move |_| remote_project.clone()));
        match git_credential_provider(database_path) {
            Some(provider) => tools.with_git_credentials(provider),
            None => tools,
        }
    })
}

fn live_linux_provider(files_root: &Path, project_root: &Path) -> LinuxRunnersProvider {
    let files_root = files_root.to_owned();
    let project_root = project_root.to_owned();
    let cache = Arc::new(std::sync::Mutex::new(None::<LinuxRunners>));
    Arc::new(move || live_linux_runners(&files_root, &project_root, &cache))
}

fn live_linux_runners(
    files_root: &Path,
    project_root: &Path,
    cache: &std::sync::Mutex<Option<LinuxRunners>>,
) -> Option<LinuxRunners> {
    let paths = read_paths(files_root).ok()?;
    if !linux_ready(&paths) {
        clear_linux_runners(cache);
        return None;
    }
    if let Some(runners) = cached_linux_runners(cache) {
        return Some(runners);
    }
    cache_linux_runners(cache, linux_runners(&paths, project_root)?)
}

fn cached_linux_runners(cache: &std::sync::Mutex<Option<LinuxRunners>>) -> Option<LinuxRunners> {
    cache.lock().ok()?.clone()
}

fn cache_linux_runners(
    cache: &std::sync::Mutex<Option<LinuxRunners>>,
    runners: LinuxRunners,
) -> Option<LinuxRunners> {
    let mut cached = cache.lock().ok()?;
    Some(cached.get_or_insert(runners).clone())
}

fn clear_linux_runners(cache: &std::sync::Mutex<Option<LinuxRunners>>) {
    if let Ok(mut cached) = cache.lock() {
        cached.take();
    }
}

fn project_default(
    database_path: &Path,
    project_root: &Path,
    project_id: &ProjectId,
) -> Option<tether_types::Executor> {
    let store = Store::open(database_path).ok()?;
    let trusted = store.is_project_trusted(project_id).ok()?;
    let (project, _) = config::load_project(project_root, trusted);
    let global_path = files_root(database_path).join("config/global.toml");
    let (global, _) = config::load_global(&global_path);
    config::effective_config(&global, &project, &config::SessionConfig::default())
        .executor_default_explicit
}

fn linux_runners(paths: &ExecutorPaths, project_root: &Path) -> Option<LinuxRunners> {
    let proot_path = paths.proot_path.as_ref()?;
    if !linux_ready(paths) {
        return None;
    }
    let make = |network| {
        Arc::new(LinuxRunner::new(ProotConfig {
            proot_path: proot_path.clone(),
            loader_path: paths.loader_path.clone(),
            linux_root: paths.linux_root.clone(),
            workspace: Some(project_root.to_owned()),
            network,
        })) as Arc<dyn tether_engine::LinuxRunnerLike>
    };
    Some(LinuxRunners {
        network_off: make(NetworkPolicy::Off),
        network_on: make(NetworkPolicy::On),
    })
}

fn linux_ready(paths: &ExecutorPaths) -> bool {
    paths.proot_path.as_ref().is_some_and(|path| path.is_file())
        && paths.loader_path.is_file()
        && matches!(
            RootfsManager::new(&paths.linux_root).status(),
            Ok(RootfsStatus::Ready { .. })
        )
}

fn linux_shell_config(
    paths: &ExecutorPaths,
    workspace: Option<PathBuf>,
    network: NetworkPolicy,
) -> Result<ProotConfig, ExecutorRuntimeError> {
    let Some(proot_path) = paths.proot_path.clone() else {
        return Err(ExecutorRuntimeError::LinuxNotReady);
    };
    let ready = proot_path.is_file()
        && paths.loader_path.is_file()
        && matches!(
            RootfsManager::new(&paths.linux_root).status(),
            Ok(RootfsStatus::Ready { .. })
        );
    if !ready {
        return Err(ExecutorRuntimeError::LinuxNotReady);
    }
    Ok(ProotConfig {
        proot_path,
        loader_path: paths.loader_path.clone(),
        linux_root: paths.linux_root.clone(),
        workspace,
        network,
    })
}

fn now_ms() -> Result<i64, ExecutorRuntimeError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|value| i64::try_from(value.as_millis()).ok())
        .ok_or(ExecutorRuntimeError::Unavailable)
}

#[cfg(test)]
#[path = "executors_tests.rs"]
mod tests;

#[cfg(test)]
mod project_default_tests {
    use super::*;

    #[test]
    fn project_default_is_none_until_a_config_file_sets_it() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("tether.db");
        let root = temp.path().join("workspace");
        fs::create_dir_all(&root).unwrap();
        let project = Store::open(&database)
            .unwrap()
            .create_project("demo", 1)
            .unwrap();

        assert_eq!(project_default(&database, &root, &project.id), None);

        fs::create_dir_all(root.join(".tether")).unwrap();
        fs::write(
            root.join(".tether/config.toml"),
            "[executor]\ndefault = \"sandbox\"\n",
        )
        .unwrap();
        assert_eq!(
            project_default(&database, &root, &project.id),
            Some(tether_types::Executor::Sandbox)
        );
    }
}
