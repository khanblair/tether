//! Exact PRoot command and environment tests.

mod fixtures;

use std::collections::BTreeMap;
use std::fs;

use tempfile::tempdir;
use tether_linux::{CommandOptions, GuestEnvironment, NetworkPolicy, ProotConfig, SessionKind};

fn command_args(command: &std::process::Command) -> Vec<String> {
    command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn environment(command: &std::process::Command) -> BTreeMap<String, String> {
    command
        .get_envs()
        .filter_map(|(name, value)| {
            value.map(|value| {
                (
                    name.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
        })
        .collect()
}

fn workspace_arguments(linux: &std::path::Path, workspace: &std::path::Path) -> Vec<String> {
    vec![
        "-r".into(),
        linux.join("rootfs/alpine").to_string_lossy().into_owned(),
        "-0".into(),
        "--link2symlink".into(),
        "--kill-on-exit".into(),
        "-b".into(),
        "/dev".into(),
        "-b".into(),
        "/proc".into(),
        "-b".into(),
        format!("{}:/tmp", linux.join("tmp").display()),
        "-b".into(),
        format!(
            "{}:/etc/resolv.conf",
            linux.join("etc/resolv.empty").display()
        ),
        "-b".into(),
        format!("{}:/etc/hosts", linux.join("etc/hosts").display()),
        "-b".into(),
        format!("{}:/workspace", workspace.display()),
        "-w".into(),
        "/workspace".into(),
        "printf".into(),
        "hi".into(),
    ]
}

fn network_arguments(linux: &std::path::Path) -> Vec<String> {
    vec![
        "-r".into(),
        linux.join("rootfs/alpine").to_string_lossy().into_owned(),
        "-0".into(),
        "--link2symlink".into(),
        "--kill-on-exit".into(),
        "-b".into(),
        "/dev".into(),
        "-b".into(),
        "/proc".into(),
        "-b".into(),
        format!("{}:/tmp", linux.join("tmp").display()),
        "-b".into(),
        format!(
            "{}:/etc/resolv.conf",
            linux.join("etc/resolv.conf").display()
        ),
        "-b".into(),
        format!("{}:/etc/hosts", linux.join("etc/hosts").display()),
        "-w".into(),
        "/".into(),
        "true".into(),
    ]
}

fn off_environment(linux: &std::path::Path) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("ALL_PROXY".into(), "http://127.0.0.1:9".into()),
        ("HOME".into(), "/root".into()),
        ("HTTP_PROXY".into(), "http://127.0.0.1:9".into()),
        ("HTTPS_PROXY".into(), "http://127.0.0.1:9".into()),
        ("LANG".into(), "C.UTF-8".into()),
        ("NO_PROXY".into(), String::new()),
        (
            "PATH".into(),
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into(),
        ),
        ("PROJECT_FLAG".into(), "yes".into()),
        (
            "PROOT_LOADER".into(),
            linux.join("loader").to_string_lossy().into(),
        ),
        (
            "PROOT_TMP_DIR".into(),
            linux.join("tmp").to_string_lossy().into(),
        ),
        ("TERM".into(), "dumb".into()),
        ("TMPDIR".into(), "/tmp".into()),
        ("http_proxy".into(), "http://127.0.0.1:9".into()),
        ("https_proxy".into(), "http://127.0.0.1:9".into()),
    ])
}

fn on_environment(linux: &std::path::Path) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("HOME".into(), "/root".into()),
        ("LANG".into(), "C.UTF-8".into()),
        (
            "PATH".into(),
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into(),
        ),
        (
            "PROOT_TMP_DIR".into(),
            linux.join("tmp").to_string_lossy().into(),
        ),
        (
            "PROOT_LOADER".into(),
            linux.join("loader").to_string_lossy().into(),
        ),
        ("TERM".into(), "dumb".into()),
        ("TMPDIR".into(), "/tmp".into()),
    ])
}

#[test]
fn workspace_run_has_exact_arguments_and_environment() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );

    let command = config
        .command(
            &["printf".into(), "hi".into()],
            &[("PROJECT_FLAG".into(), "yes".into())],
            "/workspace",
            SessionKind::Command,
        )
        .unwrap();

    assert_eq!(
        command_args(&command),
        workspace_arguments(&linux, &workspace)
    );
    assert_eq!(environment(&command), off_environment(&linux));
    assert!(!environment(&command).contains_key("HOST_SECRET"));
}

#[test]
fn no_workspace_network_run_has_exact_arguments_and_environment() {
    let folder = tempdir().unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );
    let mut config = config;
    config.network = NetworkPolicy::On;

    let command = config
        .command(&["true".into()], &[], "/", SessionKind::Command)
        .unwrap();

    assert_eq!(command_args(&command), network_arguments(&linux));
    assert_eq!(environment(&command), on_environment(&linux));
}

#[test]
fn shell_environment_uses_color_terminal() {
    let folder = tempdir().unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );

    let command = config
        .command(&["sh".into()], &[], "/", SessionKind::Shell)
        .unwrap();

    assert_eq!(environment(&command).get("TERM").unwrap(), "xterm-256color");
}

#[test]
fn stdio_command_runs_the_guest_argv_through_proot() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );

    let command = config
        .stdio_command(
            "node",
            &["server.js".into(), "a value".into()],
            &[("TOKEN".into(), "secret".into())],
            "/workspace",
        )
        .unwrap();

    let args = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(args.last().map(String::as_str), Some("a value"));
    assert!(
        args.windows(2)
            .any(|pair| pair == ["-w".to_owned(), "/workspace".to_owned()])
    );
    assert_eq!(
        environment(&command).get("TOKEN"),
        Some(&"secret".to_owned())
    );
}

#[test]
fn command_builder_rejects_each_unsafe_host_path() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let base = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );

    let mut relative_proot = base.clone();
    relative_proot.proot_path = "relative/proot".into();
    assert!(
        relative_proot
            .command(&["true".into()], &[], "/", SessionKind::Command)
            .is_err()
    );

    let mut relative_linux = base.clone();
    relative_linux.linux_root = "relative/linux".into();
    assert!(
        relative_linux
            .command(&["true".into()], &[], "/", SessionKind::Command)
            .is_err()
    );

    let mut relative_loader = base.clone();
    relative_loader.loader_path = "relative/loader".into();
    assert!(
        relative_loader
            .command(&["true".into()], &[], "/", SessionKind::Command)
            .is_err()
    );

    let mut colon_root = base.clone();
    colon_root.linux_root = folder.path().join("linux:bad");
    assert!(
        colon_root
            .command(&["true".into()], &[], "/", SessionKind::Command)
            .is_err()
    );

    let mut comma_workspace = base.clone();
    let comma = folder.path().join("work,space");
    fs::create_dir(&comma).unwrap();
    comma_workspace.workspace = Some(comma);
    assert!(
        comma_workspace
            .command(&["true".into()], &[], "/", SessionKind::Command)
            .is_err()
    );
}

#[test]
fn command_builder_rejects_bad_environment_names() {
    let folder = tempdir().unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );

    for name in ["", "1BAD", "BAD-NAME", "BAD.NAME"] {
        assert!(
            config
                .command(
                    &["true".into()],
                    &[(name.into(), "x".into())],
                    "/",
                    SessionKind::Command
                )
                .is_err()
        );
    }
}

#[test]
fn command_builder_rejects_each_forbidden_environment_name() {
    let folder = tempdir().unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );

    for name in ["PATH", "HOME", "PROOT_TMP_DIR", "LD_PRELOAD"] {
        assert!(
            config
                .command(
                    &["true".into()],
                    &[(name.into(), "x".into())],
                    "/",
                    SessionKind::Command
                )
                .is_err()
        );
    }
}

#[test]
fn command_builder_rejects_relative_parent_and_symlinked_workspace() {
    let folder = tempdir().unwrap();
    let real = folder.path().join("real");
    let link = folder.path().join("link");
    fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let config = ProotConfig {
        proot_path: folder.path().join("proot"),
        loader_path: folder.path().join("loader"),
        linux_root: folder.path().join("linux"),
        workspace: Some(link),
        network: NetworkPolicy::Off,
    };

    assert!(
        config
            .command(&["true".into()], &[], "relative", SessionKind::Command)
            .is_err()
    );
    assert!(
        config
            .command(
                &["true".into()],
                &[],
                "/workspace/../tmp",
                SessionKind::Command
            )
            .is_err()
    );
    assert!(
        config
            .command(&["true".into()], &[], "/workspace", SessionKind::Command)
            .is_err()
    );
}

#[test]
fn command_builder_rejects_empty_guest_command() {
    let folder = tempdir().unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );

    assert!(config.command(&[], &[], "/", SessionKind::Command).is_err());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The askpass contract keeps every prompt and output assertion together."
)]
fn git_auth_binds_and_tests_the_github_only_askpass_script() {
    let folder = tempdir().unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );
    let environment = vec![
        ("GIT_ASKPASS".into(), "/usr/local/bin/tether-askpass".into()),
        ("TETHER_GIT_TOKEN".into(), "github-token-12345".into()),
    ];
    let command = config
        .command(
            &["git".into(), "push".into()],
            &environment,
            "/",
            SessionKind::Command,
        )
        .unwrap();
    assert!(command_args(&command).contains(&format!(
        "{}:/usr/local/bin/tether-askpass",
        linux.join("etc/tether-askpass").display()
    )));
    let script = linux.join("etc/tether-askpass");
    for (prompt, expected) in [
        ("Username for 'https://github.com': ", "x-access-token\n"),
        (
            "Password for 'https://github.com': ",
            "github-token-12345\n",
        ),
        (
            "Password for 'https://x-access-token@github.com': ",
            "github-token-12345\n",
        ),
    ] {
        let output = std::process::Command::new("sh")
            .arg(&script)
            .arg(prompt)
            .env("TETHER_GIT_TOKEN", "github-token-12345")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    }
    for prompt in [
        "Password for 'https://example.com': ",
        "Password for 'https://github.com.evil.example': ",
        "Username for 'https://evil.example/github.com': ",
        "Password for 'https://github.com@evil.example': ",
        "Password for 'https://notgithub.com': ",
        "unknown prompt",
    ] {
        let output = std::process::Command::new("sh")
            .arg(&script)
            .arg(prompt)
            .env("TETHER_GIT_TOKEN", "github-token-12345")
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert_eq!(output.stdout, Vec::<u8>::new());
    }
    let empty = std::process::Command::new("sh")
        .arg(&script)
        .arg("Password for 'https://github.com': ")
        .env("TETHER_GIT_TOKEN", "")
        .output()
        .unwrap();
    assert!(empty.status.success());
    assert_eq!(empty.stdout, b"\n");
}

#[test]
fn guest_environment_uses_the_default_or_minimal_path() {
    let folder = tempdir().unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );
    for (kind, expected) in [
        (
            GuestEnvironment::Default,
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        ),
        (GuestEnvironment::GitAuth, "/usr/bin:/bin"),
    ] {
        let command = config
            .command_with_options(
                &["git".into()],
                &[],
                "/",
                CommandOptions {
                    kind: SessionKind::Command,
                    environment: kind,
                },
            )
            .unwrap();
        assert_eq!(
            environment(&command).get("PATH").map(String::as_str),
            Some(expected)
        );
    }
}

#[test]
fn caller_path_override_remains_rejected() {
    let folder = tempdir().unwrap();
    let linux = folder.path().join("linux");
    let config = fixtures::config(
        &linux,
        None,
        fixtures::fake_proot(folder.path(), folder.path()),
    );
    let result = config.command_with_options(
        &["git".into()],
        &[(String::from("PATH"), String::from("/tmp/attacker"))],
        "/",
        CommandOptions {
            kind: SessionKind::Command,
            environment: GuestEnvironment::GitAuth,
        },
    );
    assert!(result.is_err());
}
