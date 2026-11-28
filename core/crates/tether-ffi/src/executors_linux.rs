//! Linux runner helpers for the local executors.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tether_engine::executors::{LinuxRunners, LinuxRunnersProvider};
use tether_linux::{LinuxRunner, NetworkPolicy, ProotConfig, RootfsManager, RootfsStatus};

use super::ExecutorRuntimeError;
use super::paths::{ExecutorPaths, read_paths};

pub(super) fn live_linux_provider(files_root: &Path, project_root: &Path) -> LinuxRunnersProvider {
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

pub(super) fn linux_shell_config(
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
