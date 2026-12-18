use std::path::{Path, PathBuf};
use std::process::Command;

use crate::LinuxError;
use crate::rootfs_io::ensure_hosts;

mod command_builder;
pub use command_builder::classify_network_failure;
pub(crate) use command_builder::ensure_askpass;
use command_builder::{
    CommandPlan, append_askpass_bind, append_auth_bind, guest_environment, validate_bind_target,
    validate_cwd, validate_host_path, validate_workspace,
};

const ASKPASS_PATH: &str = "/usr/local/bin/tether-askpass";
const TOKEN_FILE_ENV: &str = "TETHER_GIT_TOKEN_FILE";
const AUTH_GUEST_DIR: &str = "/run/tether-auth";
const AUTH_GUEST_FILE: &str = "/run/tether-auth/token";
const ASKPASS_SCRIPT: &str = r#"#!/bin/sh
prompt=$1
quoted=${prompt#*\'}
[ "$quoted" != "$prompt" ] || exit 1
url=${quoted%%\'*}
[ "$url" != "$quoted" ] || exit 1
case "$url" in
  https://github.com|https://github.com/*) ;;
  https://*@github.com|https://*@github.com/*)
    user=${url#https://}
    user=${user%@github.com*}
    case "$user" in
      ""|*[!A-Za-z0-9._-]*) exit 1 ;;
    esac
    ;;
  *) exit 1 ;;
esac
case "$prompt" in
  *sername*) printf '%s\n' x-access-token ;;
  *assword*) cat /run/tether-auth/token ;;
  *) exit 1 ;;
esac
"#;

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
        let (hosts, askpass, auth_dir) = self.prepare_auth_files(extra_env)?;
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
        append_auth_bind(&mut arguments, auth_dir.as_ref());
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
    ) -> Result<(PathBuf, Option<PathBuf>, Option<PathBuf>), LinuxError> {
        let hosts = self.linux_root.join("etc/hosts");
        ensure_hosts(&hosts)?;
        validate_bind_target(&hosts, false)?;
        let auth = extra_env
            .iter()
            .any(|(name, value)| name == "GIT_ASKPASS" && value == ASKPASS_PATH);
        let token_file = extra_env
            .iter()
            .find(|(name, _)| name == TOKEN_FILE_ENV)
            .map(|(_, value)| PathBuf::from(value));
        let auth_dir = match (auth, token_file) {
            (true, Some(token_file)) => Some(prepare_auth_dir(&token_file)?),
            (true, None) => {
                return Err(LinuxError::Path("Git auth file is unavailable".into()));
            }
            (false, Some(_)) => {
                return Err(LinuxError::Path("Git auth file requires askpass".into()));
            }
            (false, None) => None,
        };
        let askpass = auth.then(|| self.linux_root.join("etc/tether-askpass"));
        if let Some(askpass) = &askpass {
            ensure_askpass(askpass)?;
            validate_bind_target(askpass, false)?;
        }
        Ok((hosts, askpass, auth_dir))
    }
}

fn is_auth_directory(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("auth-"))
}

fn is_token_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "token")
}

fn prepare_auth_dir(token_file: &Path) -> Result<PathBuf, LinuxError> {
    let parent = token_file
        .parent()
        .filter(|parent| is_auth_directory(parent))
        .ok_or_else(|| LinuxError::Path("Git auth file path rejected".into()))?;
    if !is_token_file(token_file) {
        return Err(LinuxError::Path("Git auth file path rejected".into()));
    }
    validate_bind_target(parent, true)?;
    validate_bind_target(token_file, false)?;
    Ok(parent.to_owned())
}

#[cfg(test)]
mod tests {
    use super::ASKPASS_SCRIPT;
    use std::process::Command;

    #[test]
    fn askpass_accepts_only_github_urls_in_the_prompt() {
        let directory = tempfile::tempdir().unwrap();
        let token = directory.path().join("token");
        std::fs::write(&token, "secret-token\n").unwrap();
        let script = ASKPASS_SCRIPT.replace("/run/tether-auth/token", &token.to_string_lossy());
        // Git names the host without a path ("https://github.com") unless it keeps the path.
        let cases = [
            ("https://github.com", true),
            ("https://x-access-token@github.com", true),
            ("https://github.com/o/r", true),
            ("https://x-access-token@github.com/o/r", true),
            ("https://evil.example/x@github.com/o", false),
            ("https://evil.example/x@github.com", false),
            ("https://github.com.evil.example/x", false),
            ("https://github.com.evil.example", false),
            ("http://github.com", false),
        ];
        for (url, accepted) in cases {
            let prompt = format!("Password for '{url}':");
            let output = Command::new("sh")
                .arg("-c")
                .arg(&script)
                .arg("askpass")
                .arg(prompt)
                .output()
                .unwrap();
            assert_eq!(output.status.success(), accepted, "{url}");
            assert_accepted_output(&output.stdout, accepted, url);
        }
    }

    fn assert_accepted_output(output: &[u8], accepted: bool, url: &str) {
        if accepted {
            assert_eq!(output, b"secret-token\n", "{url}");
        }
    }
}
