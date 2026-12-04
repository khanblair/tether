use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use super::{
    ASKPASS_PATH, ASKPASS_SCRIPT, AUTH_GUEST_DIR, AUTH_GUEST_FILE, CommandOptions,
    GuestEnvironment, NetworkPolicy, ProotConfig, TOKEN_FILE_ENV,
};
use crate::LinuxError;

#[derive(Debug)]
pub(super) struct CommandPlan {
    pub(super) arguments: Vec<String>,
    pub(super) environment: Vec<(String, String)>,
}

pub(super) fn guest_environment(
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
        super::SessionKind::Command => "dumb",
        super::SessionKind::Shell => "xterm-256color",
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
        let value = if name == TOKEN_FILE_ENV {
            AUTH_GUEST_FILE.to_owned()
        } else {
            value.clone()
        };
        environment.push((name.clone(), value));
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

pub(super) fn validate_cwd(cwd: &str) -> Result<(), LinuxError> {
    let path = Path::new(cwd);
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(LinuxError::Path("guest working directory rejected".into()));
    }
    Ok(())
}

pub(super) fn validate_host_path(path: &Path, label: &str) -> Result<(), LinuxError> {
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

pub(super) fn validate_workspace(path: &Path) -> Result<(), LinuxError> {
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

pub(super) fn validate_bind_target(path: &Path, directory: bool) -> Result<(), LinuxError> {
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

pub(super) fn append_askpass_bind(arguments: &mut Vec<String>, askpass: Option<&PathBuf>) {
    if let Some(askpass) = askpass {
        arguments.extend(["-b".into(), format!("{}:{ASKPASS_PATH}", askpass.display())]);
    }
}

pub(super) fn append_auth_bind(arguments: &mut Vec<String>, auth_dir: Option<&PathBuf>) {
    if let Some(auth_dir) = auth_dir {
        arguments.extend([
            "-b".into(),
            format!("{}:{AUTH_GUEST_DIR}", auth_dir.display()),
        ]);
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
