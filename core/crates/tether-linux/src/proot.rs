use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::LinuxError;
use crate::rootfs_io::ensure_hosts;

const ASKPASS_PATH: &str = "/usr/local/bin/tether-askpass";
const ASKPASS_SCRIPT: &str = "#!/bin/sh\n# Answers git's login prompts for the host github.com only, not lookalike hosts.\ncase \"$1\" in\n  *\"//github.com'\"*|*\"@github.com'\"*) ;;\n  *) exit 1 ;;\nesac\ncase \"$1\" in\n  *sername*) printf '%s\\n' x-access-token ;;\n  *assword*) printf '%s\\n' \"$TETHER_GIT_TOKEN\" ;;\n  *) exit 1 ;;\nesac\n";

/// Whether guest processes may use the project's network configuration.
///
/// This is a best-effort block. A program that connects to a raw IP address
/// can still bypass the resolver and proxy settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkPolicy {
    /// Disable normal resolver and proxy based network access.
    #[default]
    Off,
    /// Bind the configured resolver and leave proxy variables unset.
    On,
}

/// Selects the guest terminal environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// A non-interactive command with a dumb terminal.
    Command,
    /// An interactive shell with color terminal support.
    Shell,
}

/// Selects the fixed guest `PATH` for one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuestEnvironment {
    /// The normal Linux command environment.
    #[default]
    Default,
    /// The restricted environment used for an approved GitHub command.
    GitAuth,
}

/// Options that control one PRoot command's terminal and environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandOptions {
    /// The guest terminal kind.
    pub kind: SessionKind,
    /// The fixed environment selected for the run.
    pub environment: GuestEnvironment,
}

/// Host paths and guest arguments needed to launch PRoot.
#[derive(Debug, Clone)]
pub struct ProotConfig {
    /// Absolute path to the PRoot executable.
    pub proot_path: PathBuf,
    /// Absolute path to the PRoot loader.
    pub loader_path: PathBuf,
    /// The private Linux storage directory.
    pub linux_root: PathBuf,
    /// Optional real project directory mounted at `/workspace`.
    pub workspace: Option<PathBuf>,
    /// Per-project network policy.
    pub network: NetworkPolicy,
}

impl ProotConfig {
    /// Builds the PRoot command used by a non-interactive stdio server.
    ///
    /// # Errors
    /// Rejects the same host paths, guest working directory, and environment names as a normal
    /// Linux command.
    pub fn stdio_command(
        &self,
        command: &str,
        args: &[String],
        env: &[(String, String)],
        cwd: &str,
    ) -> Result<Command, LinuxError> {
        let mut guest_argv = Vec::with_capacity(args.len() + 1);
        guest_argv.push(command.to_owned());
        guest_argv.extend(args.iter().cloned());
        self.command_with_options(
            &guest_argv,
            env,
            cwd,
            CommandOptions {
                kind: SessionKind::Command,
                environment: GuestEnvironment::Default,
            },
        )
    }

    /// Builds the exact host command and scrubbed environment for one guest run.
    ///
    /// # Errors
    /// Rejects unsafe host paths, guest working directories, and environment names.
    pub fn command(
        &self,
        guest_argv: &[String],
        extra_env: &[(String, String)],
        cwd: &str,
        kind: SessionKind,
    ) -> Result<Command, LinuxError> {
        self.command_with_options(
            guest_argv,
            extra_env,
            cwd,
            CommandOptions {
                kind,
                environment: GuestEnvironment::Default,
            },
        )
    }

    /// Builds a command with typed terminal and environment options.
    ///
    /// # Errors
    /// Rejects unsafe host paths, guest working directories, and environment names.
    pub fn command_with_options(
        &self,
        guest_argv: &[String],
        extra_env: &[(String, String)],
        cwd: &str,
        options: CommandOptions,
    ) -> Result<Command, LinuxError> {
        let plan = self.plan_with_options(guest_argv, extra_env, cwd, options)?;
        let mut command = Command::new(&self.proot_path);
        command.args(plan.arguments);
        command.env_clear();
        for (name, value) in plan.environment {
            command.env(name, value);
        }
        Ok(command)
    }

    fn plan_with_options(
        &self,
        guest_argv: &[String],
        extra_env: &[(String, String)],
        cwd: &str,
        options: CommandOptions,
    ) -> Result<CommandPlan, LinuxError> {
        validate_host_path(&self.proot_path, "PRoot")?;
        validate_host_path(&self.linux_root, "Linux storage")?;
        if guest_argv.is_empty() {
            return Err(LinuxError::Path("guest command is empty".into()));
        }
        validate_cwd(cwd)?;
        let rootfs = self.linux_root.join("rootfs/alpine");
        let tmp = self.linux_root.join("tmp");
        let empty_resolv = self.linux_root.join("etc/resolv.empty");
        let network_resolv = self.linux_root.join("etc/resolv.conf");
        validate_bind_target(&rootfs, true)?;
        validate_bind_target(&tmp, true)?;
        validate_bind_target(&empty_resolv, false)?;
        validate_bind_target(&network_resolv, false)?;
        let (hosts, askpass) = self.prepare_auth_files(extra_env)?;
        let mut arguments = vec![
            "-r".into(),
            rootfs.to_string_lossy().into_owned(),
            "-0".into(),
            "--link2symlink".into(),
            "--kill-on-exit".into(),
            "-b".into(),
            "/dev".into(),
            "-b".into(),
            "/proc".into(),
            "-b".into(),
            format!("{}:/tmp", tmp.display()),
        ];
        let resolv = match self.network {
            NetworkPolicy::Off => empty_resolv,
            NetworkPolicy::On => network_resolv,
        };
        arguments.extend([
            "-b".into(),
            format!("{}:/etc/resolv.conf", resolv.display()),
        ]);
        arguments.extend(["-b".into(), format!("{}:/etc/hosts", hosts.display())]);
        append_askpass_bind(&mut arguments, askpass.as_ref());
        if let Some(workspace) = &self.workspace {
            validate_workspace(workspace)?;
            arguments.extend(["-b".into(), format!("{}:/workspace", workspace.display())]);
        }
        arguments.extend(["-w".into(), cwd.into()]);
        arguments.extend(guest_argv.iter().cloned());
        let environment = guest_environment(self, extra_env, options)?;
        Ok(CommandPlan {
            arguments,
            environment,
        })
    }

    fn prepare_auth_files(
        &self,
        extra_env: &[(String, String)],
    ) -> Result<(PathBuf, Option<PathBuf>), LinuxError> {
        let hosts = self.linux_root.join("etc/hosts");
        ensure_hosts(&hosts)?;
        validate_bind_target(&hosts, false)?;
        let auth = extra_env
            .iter()
            .any(|(name, value)| name == "GIT_ASKPASS" && value == ASKPASS_PATH);
        let askpass = auth.then(|| self.linux_root.join("etc/tether-askpass"));
        if let Some(askpass) = &askpass {
            ensure_askpass(askpass)?;
            validate_bind_target(askpass, false)?;
        }
        Ok((hosts, askpass))
    }
}

#[derive(Debug)]
pub(crate) struct CommandPlan {
    pub(crate) arguments: Vec<String>,
    pub(crate) environment: Vec<(String, String)>,
}

fn guest_environment(
    config: &ProotConfig,
    extra_env: &[(String, String)],
    options: CommandOptions,
) -> Result<Vec<(String, String)>, LinuxError> {
    let mut environment = vec![(
        "PROOT_TMP_DIR".into(),
        config.linux_root.join("tmp").to_string_lossy().into_owned(),
    )];
    validate_host_path(&config.loader_path, "PRoot loader")?;
    environment.push((
        "PROOT_LOADER".into(),
        config.loader_path.to_string_lossy().into_owned(),
    ));
    let term = match options.kind {
        SessionKind::Command => "dumb",
        SessionKind::Shell => "xterm-256color",
    };
    let path = match options.environment {
        GuestEnvironment::Default => "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        GuestEnvironment::GitAuth => "/usr/bin:/bin",
    };
    environment.extend([
        ("HOME".into(), "/root".into()),
        ("PATH".into(), path.into()),
        ("LANG".into(), "C.UTF-8".into()),
        ("TMPDIR".into(), "/tmp".into()),
        ("TERM".into(), term.into()),
    ]);
    if config.network == NetworkPolicy::Off {
        environment.extend([
            ("http_proxy".into(), "http://127.0.0.1:9".into()),
            ("https_proxy".into(), "http://127.0.0.1:9".into()),
            ("HTTP_PROXY".into(), "http://127.0.0.1:9".into()),
            ("HTTPS_PROXY".into(), "http://127.0.0.1:9".into()),
            ("ALL_PROXY".into(), "http://127.0.0.1:9".into()),
            ("NO_PROXY".into(), String::new()),
        ]);
    }
    for (name, value) in extra_env {
        validate_env_name(name)?;
        if name == "PATH" || name == "HOME" || name.starts_with("PROOT_") || name.starts_with("LD_")
        {
            return Err(LinuxError::Path("environment variable is reserved".into()));
        }
        environment.push((name.clone(), value.clone()));
    }
    Ok(environment)
}

fn validate_env_name(name: &str) -> Result<(), LinuxError> {
    let mut bytes = name.bytes();
    let valid = bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if valid {
        Ok(())
    } else {
        Err(LinuxError::Path("environment name rejected".into()))
    }
}

fn validate_cwd(cwd: &str) -> Result<(), LinuxError> {
    let path = Path::new(cwd);
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(LinuxError::Path("guest working directory rejected".into()));
    }
    Ok(())
}

fn validate_host_path(path: &Path, label: &str) -> Result<(), LinuxError> {
    let text = path.to_string_lossy();
    if !path.is_absolute()
        || text
            .bytes()
            .any(|byte| matches!(byte, b':' | b',' | 0 | b'\n' | b'\r'))
    {
        return Err(LinuxError::Path(format!("{label} path rejected")));
    }
    Ok(())
}

fn validate_workspace(path: &Path) -> Result<(), LinuxError> {
    validate_host_path(path, "workspace")?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| LinuxError::Path("workspace is unavailable".into()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(LinuxError::Path(
            "workspace must be a real directory".into(),
        ));
    }
    Ok(())
}

fn validate_bind_target(path: &Path, directory: bool) -> Result<(), LinuxError> {
    validate_host_path(path, "Linux bind")?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| LinuxError::Path("Linux bind is unavailable".into()))?;
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(LinuxError::Path("Linux bind target is not real".into()));
    }
    Ok(())
}

pub(crate) fn ensure_askpass(path: &Path) -> Result<(), LinuxError> {
    let parent = path
        .parent()
        .ok_or_else(|| LinuxError::Path("askpass path has no parent".into()))?;
    std::fs::create_dir_all(parent)
        .map_err(|_| LinuxError::Path("askpass directory is unavailable".into()))?;
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(LinuxError::Path("askpass path is a symlink".into()));
        }
        Ok(metadata) if metadata.is_file() => return Ok(()),
        Ok(_) => return Err(LinuxError::Path("askpass path is not a file".into())),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(LinuxError::Path("askpass path is unavailable".into()));
        }
        Err(_) => {}
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|_| LinuxError::Path("askpass file could not be created".into()))?;
    file.write_all(ASKPASS_SCRIPT.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|_| LinuxError::Path("askpass file could not be written".into()))?;
    #[cfg(unix)]
    std::fs::set_permissions(
        &temporary,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .map_err(|_| LinuxError::Path("askpass permissions could not be set".into()))?;
    std::fs::rename(&temporary, path)
        .map_err(|_| LinuxError::Path("askpass file could not be installed".into()))
}

fn append_askpass_bind(arguments: &mut Vec<String>, askpass: Option<&PathBuf>) {
    if let Some(askpass) = askpass {
        arguments.extend(["-b".into(), format!("{}:{ASKPASS_PATH}", askpass.display())]);
    }
}

/// Classifies common package and tool failures caused by the offline policy.
#[must_use]
pub fn classify_network_failure(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    let markers = [
        "temporary error",
        "temporary failure in name resolution",
        "enotfound",
        "eai_again",
        "econnrefused 127.0.0.1:9",
        "could not resolve host",
        "spurious network error",
        "network is unreachable",
        "failed to resolve",
        "max retries exceeded",
        "failed to establish a new connection",
    ];
    markers.iter().any(|marker| lower.contains(marker))
        || (lower.contains("unable to select packages") && lower.contains("fetch"))
}
