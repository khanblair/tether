//! Runner lifecycle and stream tests.

mod fixtures;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use tempfile::tempdir;
use tether_linux::{LinuxRunner, RunCommand, RunOutcome, RunRequest};
use tokio_util::sync::CancellationToken;

#[test]
fn runner_forwards_stdout_and_stderr_as_separate_streams() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace),
        fixtures::fake_proot(folder.path(), folder.path().join("workspace").as_path()),
    );
    let runner = LinuxRunner::new(config);
    let request = RunRequest {
        command: RunCommand::Shell("printf out; printf err >&2; exit 9".into()),
        timeout: Some(Duration::from_secs(10)),
        ..RunRequest::default()
    };
    let mut output = fixtures::Collected::new();

    let report = runner
        .run(&request, &mut output, &CancellationToken::new())
        .unwrap();

    assert_eq!(report.outcome, RunOutcome::Exited(9));
    assert_eq!(output.stdout.concat(), b"out");
    assert_eq!(output.stderr.concat(), b"err");
}

#[test]
fn runner_reports_exact_cap_and_truncation() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );
    let runner = LinuxRunner::new(config);
    let request = RunRequest {
        command: RunCommand::Shell("printf 12345; printf 67890 >&2".into()),
        output_cap_bytes: 7,
        timeout: Some(Duration::from_secs(10)),
        ..RunRequest::default()
    };
    let mut output = fixtures::Collected::new();

    let report = runner
        .run(&request, &mut output, &CancellationToken::new())
        .unwrap();

    assert_eq!(report.outcome, RunOutcome::Exited(0));
    assert_eq!(report.output_bytes, 7);
    assert!(report.output_truncated);
    assert_eq!(
        output.stdout.concat().len() + output.stderr.concat().len(),
        7
    );
}

#[test]
fn runner_cancelled_before_start_kills_child() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );
    let runner = LinuxRunner::new(config);
    let request = RunRequest {
        command: RunCommand::Shell("sleep 10".into()),
        timeout: Some(Duration::from_secs(2)),
        ..RunRequest::default()
    };
    let token = CancellationToken::new();
    token.cancel();
    let mut output = fixtures::Collected::new();

    let report = runner.run(&request, &mut output, &token).unwrap();

    assert_eq!(report.outcome, RunOutcome::Cancelled);
}

#[cfg(unix)]
#[test]
fn runner_cancellation_kills_children_and_allows_a_second_command() {
    let (_folder, runner, workspace) = runner_fixture();
    let request = RunRequest {
        command: RunCommand::Shell(
            "sleep 30 & child=$!; echo $child > child.pid; wait $child".into(),
        ),
        timeout: Some(Duration::from_secs(5)),
        ..RunRequest::default()
    };
    let cancel = CancellationToken::new();
    let pid_file = workspace.join("child.pid");
    let watcher = cancel_when_file_exists(pid_file, cancel.clone());
    let mut output = fixtures::Collected::new();
    let report = runner.run(&request, &mut output, &cancel).unwrap();
    watcher.join().unwrap();

    assert_eq!(report.outcome, RunOutcome::Cancelled);
    let child_pid = fs::read_to_string(workspace.join("child.pid"))
        .unwrap()
        .trim()
        .to_owned();
    wait_for_process_to_stop(&child_pid);
    run_second_command(&runner);
}

#[cfg(unix)]
#[test]
fn runner_timeout_kills_children() {
    let (_folder, runner, workspace) = runner_fixture();
    let request = RunRequest {
        command: RunCommand::Shell(
            "sleep 30 & child=$!; echo $child > child.pid; wait $child".into(),
        ),
        timeout: Some(Duration::from_secs(2)),
        ..RunRequest::default()
    };
    let mut output = fixtures::Collected::new();

    let report = runner
        .run(&request, &mut output, &CancellationToken::new())
        .unwrap();

    assert_eq!(report.outcome, RunOutcome::TimedOut);
    let child_pid = fs::read_to_string(workspace.join("child.pid"))
        .unwrap()
        .trim()
        .to_owned();
    wait_for_process_to_stop(&child_pid);
}

#[cfg(unix)]
fn runner_fixture() -> (tempfile::TempDir, LinuxRunner, PathBuf) {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );
    (folder, LinuxRunner::new(config), workspace)
}

#[cfg(unix)]
fn cancel_when_file_exists(path: PathBuf, token: CancellationToken) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let _ = (0..1_000).find(|_| file_exists_after_delay(&path));
        token.cancel();
    })
}

#[cfg(unix)]
fn file_exists_after_delay(path: &Path) -> bool {
    if path.is_file() {
        return true;
    }
    thread::sleep(Duration::from_millis(5));
    false
}

#[cfg(unix)]
fn wait_for_process_to_stop(pid: &str) {
    for _ in 0..200 {
        if !process_is_running(pid) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !process_is_running(pid),
        "child process {pid} survived cancellation"
    );
}

#[cfg(unix)]
fn run_second_command(runner: &LinuxRunner) {
    let second = RunRequest {
        command: RunCommand::Shell("printf second".into()),
        ..RunRequest::default()
    };
    let mut output = fixtures::Collected::new();
    let report = runner
        .run(&second, &mut output, &CancellationToken::new())
        .unwrap();
    assert_eq!(report.outcome, RunOutcome::Exited(0));
    assert_eq!(output.stdout.concat(), b"second");
}

#[cfg(unix)]
fn process_is_running(pid: &str) -> bool {
    let proc_stat = format!("/proc/{pid}/stat");
    if let Ok(stat) = fs::read_to_string(proc_stat) {
        return stat
            .rsplit_once(") ")
            .and_then(|(_, rest)| rest.chars().next())
            .is_some_and(|state| state != 'Z');
    }
    Command::new("/bin/kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn runner_maps_guest_workspace_to_host_workspace() {
    let folder = tempdir().unwrap();
    let workspace = folder.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let config = fixtures::config(
        &folder.path().join("linux"),
        Some(workspace.clone()),
        fixtures::fake_proot(folder.path(), &workspace),
    );
    let runner = LinuxRunner::new(config);
    let request = RunRequest {
        command: RunCommand::Shell("pwd; printf data > created".into()),
        cwd: "/workspace".into(),
        timeout: Some(Duration::from_secs(10)),
        ..RunRequest::default()
    };
    let mut output = fixtures::Collected::new();

    runner
        .run(&request, &mut output, &CancellationToken::new())
        .unwrap();

    assert_eq!(
        output.stdout.concat(),
        format!("{}\n", workspace.display()).as_bytes()
    );
    assert_eq!(fs::read(workspace.join("created")).unwrap(), b"data");
}
