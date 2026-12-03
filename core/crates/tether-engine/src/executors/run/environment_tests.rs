use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::{BackgroundProcesses, LinuxRunnerLike};
use super::RunTools;
use super::environment::{AuthScratch, extra_env};
use super::run_tests::{
    CaptureEnvironmentRunner, assert_git_environment, git_auth_tools, run_tools_with_runner,
};
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};
use tether_linux::{LinuxError, LinuxRunReport, OutputSink, RunOutcome, RunRequest};
use tether_secrets::Secret;
use tether_types::{SessionId, ToolCallId};
use tether_vcs::Identity;
use tether_workspace::PathGuard;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

fn env_value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
    environment
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn git_auth_environment_pins_transport_and_config_sources() {
    let provider: super::environment::GitIdentityProvider = Arc::new(|| None);
    let environment = extra_env(
        &provider,
        Some(std::path::Path::new("/private/run-scratch/auth-a/token")),
    );

    assert_eq!(env_value(&environment, "GIT_ALLOW_PROTOCOL"), Some("https"));
    assert_eq!(env_value(&environment, "GIT_CONFIG_NOSYSTEM"), Some("1"));
    assert_eq!(
        env_value(&environment, "GIT_CONFIG_GLOBAL"),
        Some("/dev/null")
    );
    assert_eq!(
        env_value(&environment, "TETHER_GIT_TOKEN_FILE"),
        Some("/private/run-scratch/auth-a/token")
    );
    assert!(
        environment
            .iter()
            .all(|(_, value)| value != "ghp_test_token_value")
    );
}

#[test]
fn second_run_tools_keeps_live_auth_scratch() {
    let root = tempfile::tempdir().unwrap();
    let packs = root.path().join("packs");
    let first = RunTools::new(packs.clone()).unwrap();
    let scratch = AuthScratch::create(&packs, &Secret::from_text("test-token")).unwrap();
    let token_path = scratch.token_path().to_path_buf();
    let directory = token_path.parent().unwrap().to_path_buf();

    let second = RunTools::new(packs).unwrap();

    assert!(directory.is_dir());
    assert!(token_path.is_file());
    drop((first, second));
    scratch.cleanup();
}

#[test]
fn first_run_tools_removes_stale_auth_scratch() {
    let root = tempfile::tempdir().unwrap();
    let packs = root.path().join("packs");
    let scratch_root = root.path().join("run-scratch");
    let stale = scratch_root.join("auth-stale");
    std::fs::create_dir_all(&stale).unwrap();
    std::fs::write(stale.join("token"), "stale").unwrap();
    std::fs::write(scratch_root.join("keep.txt"), "keep").unwrap();

    let _tools = RunTools::new(packs).unwrap();

    assert!(!stale.exists());
    assert!(scratch_root.join("keep.txt").is_file());
}

#[test]
fn auth_scratch_cleanup_removes_token_and_directory() {
    let root = tempfile::tempdir().unwrap();
    let scratch =
        AuthScratch::create(&root.path().join("packs"), &Secret::from_text("test-token")).unwrap();
    let token_path = scratch.token_path().to_path_buf();
    let directory = token_path.parent().unwrap().to_path_buf();

    scratch.cleanup();

    assert!(!token_path.exists());
    assert!(!directory.exists());
}

#[test]
fn unreadable_stale_directory_does_not_stop_sweep() {
    let root = tempfile::tempdir().unwrap();
    let scratch_root = root.path().join("run-scratch");
    let blocked = scratch_root.join("auth-blocked");
    let stale = scratch_root.join("auth-stale");
    std::fs::create_dir_all(&blocked).unwrap();
    std::fs::create_dir(&stale).unwrap();
    std::fs::write(blocked.join("token"), "blocked").unwrap();
    std::fs::write(blocked.join("probe"), "probe").unwrap();
    std::fs::write(stale.join("token"), "stale").unwrap();
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o500)).unwrap();
    if std::fs::remove_file(blocked.join("probe")).is_ok() {
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o700)).unwrap();
        return;
    }

    let result = RunTools::new(root.path().join("packs"));
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(result.is_ok());
    assert!(blocked.join("token").is_file());
    assert!(!stale.exists());
}

async fn execute_call(
    tools: &mut RunTools,
    call: PreparedCall,
    guard: &PathGuard,
    call_id: &str,
) -> ToolOutput {
    execute_result(tools, call, guard, call_id, CancellationToken::new())
        .await
        .unwrap()
}

async fn execute_result(
    tools: &mut RunTools,
    call: PreparedCall,
    guard: &PathGuard,
    call_id: &str,
    cancel: CancellationToken,
) -> Result<ToolOutput, String> {
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    tools
        .execute(
            call,
            ExecuteContext {
                session_id: &SessionId::new("session"),
                tool_call_id: &ToolCallId::new(call_id),
                cancel,
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
}

#[derive(Clone, Copy)]
enum AuthRunOutcome {
    Success,
    Failure,
    Cancel,
}

type ObservedAuth = Arc<Mutex<Option<(PathBuf, u32, u32)>>>;

struct AuthLifecycleRunner {
    observed: ObservedAuth,
    started: Arc<Notify>,
    outcome: AuthRunOutcome,
}

impl LinuxRunnerLike for AuthLifecycleRunner {
    fn run(
        &self,
        request: &RunRequest,
        _sink: &mut dyn OutputSink,
        cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        let token_file = PathBuf::from(
            env_value(&request.extra_env, "TETHER_GIT_TOKEN_FILE")
                .expect("Git auth supplies a token file"),
        );
        let file_mode = std::fs::metadata(&token_file)
            .expect("token file exists during the run")
            .permissions()
            .mode();
        let dir = token_file.parent().expect("token file has a directory");
        let dir_mode = std::fs::metadata(dir)
            .expect("token directory exists during the run")
            .permissions()
            .mode();
        *self.observed.lock().unwrap() = Some((token_file, file_mode, dir_mode));
        self.started.notify_one();
        if matches!(self.outcome, AuthRunOutcome::Cancel) {
            wait_for_cancel(cancel);
            return Ok(LinuxRunReport {
                outcome: RunOutcome::Cancelled,
                elapsed: Duration::from_millis(1),
                output_bytes: 0,
                output_truncated: false,
            });
        }
        if matches!(self.outcome, AuthRunOutcome::Failure) {
            return Err(LinuxError::Process("runner failed".into()));
        }
        Ok(LinuxRunReport {
            outcome: RunOutcome::Exited(0),
            elapsed: Duration::from_millis(1),
            output_bytes: 0,
            output_truncated: false,
        })
    }
}

#[tokio::test]
async fn git_auth_scratch_has_private_modes_and_is_removed_for_every_outcome() {
    for outcome in [AuthRunOutcome::Success, AuthRunOutcome::Failure] {
        run_auth_outcome(outcome).await;
    }
    run_auth_cancel().await;
}

fn wait_for_cancel(cancel: &CancellationToken) {
    while !cancel.is_cancelled() {
        std::thread::park_timeout(Duration::from_millis(1));
    }
}

async fn run_auth_outcome(outcome: AuthRunOutcome) {
    let root = tempfile::tempdir().unwrap();
    let observed = Arc::new(Mutex::new(None));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(AuthLifecycleRunner {
        observed: Arc::clone(&observed),
        started: Arc::new(Notify::new()),
        outcome,
    });
    let (mut tools, guard) = git_auth_tools(root.path(), runner, true);
    tools = tools.with_git_baseline(Arc::new(|| Ok(())));
    let call = auth_call(&tools, &guard);
    let result = execute_result(
        &mut tools,
        call,
        &guard,
        "auth-lifecycle",
        CancellationToken::new(),
    )
    .await;
    assert_eq!(result.is_err(), matches!(outcome, AuthRunOutcome::Failure));
    assert_auth_file_was_private_and_removed(&observed);
}

async fn run_auth_cancel() {
    let root = tempfile::tempdir().unwrap();
    let observed = Arc::new(Mutex::new(None));
    let started = Arc::new(Notify::new());
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(AuthLifecycleRunner {
        observed: Arc::clone(&observed),
        started: Arc::clone(&started),
        outcome: AuthRunOutcome::Cancel,
    });
    let (mut tools, guard) = git_auth_tools(root.path(), runner, true);
    tools = tools.with_git_baseline(Arc::new(|| Ok(())));
    let call = auth_call(&tools, &guard);
    let cancel = CancellationToken::new();
    let mut execution = Box::pin(execute_result(
        &mut tools,
        call,
        &guard,
        "auth-cancel",
        cancel.clone(),
    ));
    tokio::select! {
        result = &mut execution => panic!("run ended before cancellation: {result:?}"),
        () = started.notified() => {
            cancel.cancel();
            assert!(execution.await.is_ok());
        }
    }
    assert_auth_file_was_private_and_removed(&observed);
}

fn auth_call(tools: &RunTools, guard: &PathGuard) -> PreparedCall {
    tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard },
        )
        .unwrap()
}

fn assert_auth_file_was_private_and_removed(observed: &ObservedAuth) {
    let (token_file, file_mode, dir_mode) = observed.lock().unwrap().take().unwrap();
    assert_eq!(file_mode & 0o777, 0o600);
    assert_eq!(dir_mode & 0o777, 0o700);
    assert!(!token_file.exists());
}

#[tokio::test]
async fn linux_foreground_and_background_read_identity_when_they_start() {
    let root = tempfile::tempdir().unwrap();
    let environments = Arc::new(Mutex::new(Vec::new()));
    let identity = Arc::new(Mutex::new(None::<Identity>));
    let identity_for_provider = Arc::clone(&identity);
    let provider = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::clone(&environments),
        output: Some("Local: http://localhost:5123/\n".into()),
    });
    let runner: Arc<dyn LinuxRunnerLike> = provider;
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    tools = tools.with_git_identity(Arc::new(move || {
        identity_for_provider.lock().unwrap().clone()
    }));

    let foreground = tools
        .prepare(
            "run",
            r#"{"command":"git status","executor":"linux"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    *identity.lock().unwrap() = Some(Identity {
        name: "Blair Khan".into(),
        email: "blair@example.test".into(),
    });
    execute_call(&mut tools, foreground, &guard, "foreground").await;

    let sink: Arc<dyn crate::EventSink> = Arc::new(super::run_tests::TestSink);
    let manager = Arc::new(BackgroundProcesses::new(SessionId::new("session"), sink));
    tools.background = Some(Arc::clone(&manager));
    let background = tools
        .prepare(
            "run",
            r#"{"command":"git fetch","executor":"linux","background":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute_call(&mut tools, background, &guard, "background").await;
    manager.shutdown();

    let captured = environments.lock().unwrap();
    assert_eq!(captured.len(), 2);
    for environment in captured.iter() {
        assert_git_environment(environment, Some(("Blair Khan", "blair@example.test")));
    }
}

#[tokio::test]
async fn linux_run_without_saved_identity_keeps_only_safe_git_values() {
    let root = tempfile::tempdir().unwrap();
    let environments = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::clone(&environments),
        output: None,
    });
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git status","executor":"linux"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute_call(&mut tools, call, &guard, "call").await;

    assert_git_environment(&environments.lock().unwrap()[0], None);
}

#[tokio::test]
async fn git_login_failures_get_the_hint_only_for_git_commands() {
    let advice = "Next: the git command line has no GitHub login. Use git_push for pushing, or the git tools for the rest. If you must use the command line, run the same single git command again with git_auth: true and the person will be asked.";
    for marker in [
        "fatal: could not read Username for 'https://github.com'",
        "fatal: could not read Password for 'https://github.com'",
        "fatal: terminal prompts disabled",
        "fatal: Authentication failed",
        "fatal: Invalid username or password",
        "remote: HTTP Basic: Access denied",
        "The requested URL returned error: 401",
        "The requested URL returned error: 403",
    ] {
        let output = output_for_command(marker, "git push").await;
        assert!(output.contains(advice), "{marker}");
    }

    let output = output_for_command("fatal: terminal prompts disabled", "npm install").await;
    assert!(!output.contains(advice));
}

async fn output_for_command(marker: &str, command: &str) -> String {
    let root = tempfile::tempdir().unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::new(Mutex::new(Vec::new())),
        output: Some(marker.into()),
    });
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    let arguments = format!(r#"{{"command":"{command}","executor":"linux"}}"#);
    let call = tools
        .prepare("run", &arguments, &PrepareContext { guard: &guard })
        .unwrap();
    execute_call(&mut tools, call, &guard, "call").await.text
}
