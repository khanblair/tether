//! PRoot-backed MCP stdio process launching.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tether_linux::{NetworkPolicy, ProotConfig, RootfsManager, RootfsStatus};
use tether_mcp::{StdioLaunchFuture, StdioLaunchSpec, StdioLauncher, TokioStdioLauncher};

const LINUX_REQUIRED: &str = "linux_mode_required: install or repair Linux mode";

/// Launches MCP stdio servers inside the project's Linux workspace.
#[derive(Clone)]
pub(crate) struct ProotStdioLauncher {
    files_root: PathBuf,
    workspace: PathBuf,
    network: Arc<dyn Fn() -> NetworkPolicy + Send + Sync>,
}

impl ProotStdioLauncher {
    /// Creates a launcher for one project workspace.
    #[must_use]
    pub(crate) fn new(files_root: &Path, workspace: &Path, network: NetworkPolicy) -> Self {
        Self::new_with_network(files_root, workspace, Arc::new(move || network))
    }

    /// Creates a launcher that reads network policy before every launch.
    pub(crate) fn new_with_network(
        files_root: &Path,
        workspace: &Path,
        network: Arc<dyn Fn() -> NetworkPolicy + Send + Sync>,
    ) -> Self {
        Self {
            files_root: files_root.to_owned(),
            workspace: workspace.to_owned(),
            network,
        }
    }

    /// Returns whether the installed Linux mode can launch a process.
    #[must_use]
    pub(crate) fn linux_ready(&self) -> bool {
        proot_config(&self.files_root, &self.workspace, NetworkPolicy::Off).is_ok()
    }
}

impl StdioLauncher for ProotStdioLauncher {
    #[expect(
        clippy::excessive_nesting,
        reason = "The launcher keeps Linux setup and process conversion together."
    )]
    fn launch(&self, spec: StdioLaunchSpec) -> StdioLaunchFuture {
        let files_root = self.files_root.clone();
        let workspace = self.workspace.clone();
        if !self.linux_ready() {
            return Box::pin(async { Err(LINUX_REQUIRED.to_owned()) });
        }
        let network = (self.network)();
        Box::pin(async move {
            let config = proot_config(&files_root, &workspace, network)?;
            let command = config
                .stdio_command(&spec.command, &spec.args, &spec.env, "/workspace")
                .map_err(|error| error.to_string())?;
            let program = command.get_program().to_string_lossy().into_owned();
            let args = command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            let env = command
                .get_envs()
                .filter_map(|(name, value)| value.map(|value| env_entry(name, value)))
                .collect();
            TokioStdioLauncher
                .launch(StdioLaunchSpec {
                    command: program,
                    args,
                    env,
                    cwd: None,
                })
                .await
        })
    }
}

fn proot_config(
    files_root: &Path,
    workspace: &Path,
    network: NetworkPolicy,
) -> Result<ProotConfig, String> {
    let values = read_executor_paths(files_root)?;
    let proot_path = values.2.ok_or_else(|| LINUX_REQUIRED.to_owned())?;
    if !proot_path.is_file()
        || !values.3.is_file()
        || !matches!(
            RootfsManager::new(&values.1).status(),
            Ok(RootfsStatus::Ready { .. })
        )
    {
        return Err(LINUX_REQUIRED.to_owned());
    }
    Ok(ProotConfig {
        proot_path,
        loader_path: values.3,
        linux_root: values.1,
        workspace: Some(workspace.to_owned()),
        network,
    })
}

fn read_executor_paths(
    files_root: &Path,
) -> Result<(PathBuf, PathBuf, Option<PathBuf>, PathBuf), String> {
    let text = std::fs::read_to_string(files_root.join("executors/paths.conf"))
        .map_err(|_| LINUX_REQUIRED.to_owned())?;
    let mut packs = None;
    let mut linux = None;
    let mut proot = None;
    let mut loader = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "packs_root" => packs = Some(PathBuf::from(value)),
            "linux_root" => linux = Some(PathBuf::from(value)),
            "proot_path" => proot = Some(PathBuf::from(value)),
            "loader_path" => loader = Some(PathBuf::from(value)),
            _ => {}
        }
    }
    Ok((
        packs.ok_or_else(|| LINUX_REQUIRED.to_owned())?,
        linux.ok_or_else(|| LINUX_REQUIRED.to_owned())?,
        proot,
        loader.ok_or_else(|| LINUX_REQUIRED.to_owned())?,
    ))
}

/// Returns whether a launcher error asks the app to install Linux mode.
/// Converts one environment pair from a launch command into owned text.
fn env_entry(name: &OsStr, value: &OsStr) -> (String, String) {
    (
        name.to_string_lossy().into_owned(),
        value.to_string_lossy().into_owned(),
    )
}

pub(crate) fn is_linux_required(error: &str) -> bool {
    error.contains(LINUX_REQUIRED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tether_mcp::{StdioLaunchSpec, StdioLauncher};

    #[tokio::test]
    async fn missing_linux_mode_returns_the_typed_setup_marker() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = ProotStdioLauncher::new(temp.path(), temp.path(), NetworkPolicy::Off);
        assert!(!launcher.linux_ready());
        let result = launcher
            .launch(StdioLaunchSpec {
                command: "node".into(),
                args: vec!["server.js".into()],
                env: Vec::new(),
                cwd: Some("/workspace".into()),
            })
            .await;
        let error = result
            .err()
            .expect("missing Linux mode unexpectedly launched a process");
        assert!(is_linux_required(&error));
    }
}
