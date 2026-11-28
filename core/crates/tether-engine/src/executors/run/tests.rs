use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::{BackgroundProcesses, LinuxRunnerLike, LinuxRunners};
use tether_linux::{LinuxError, LinuxRunReport, OutputSink, RunOutcome, RunRequest};
use tether_secrets::Secret;
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::run_support::{append_user_args, format_result, parse_run_result, trim_output};
use super::{GitCredentialProvider, RunTools};
use crate::executors::{CiExecutor, CiRunRequest, ExecutorError, RunReport, RunStatus};
use crate::permissions::Effect;
use crate::permissions::rule_for;
use crate::tool_loop::{ExecuteContext, ToolOutput};
use crate::tool_loop::{PrepareContext, ToolHandler};
use tether_providers::BoxFuture;

struct TestCi;

struct TestGitCredentials {
    signed_in: bool,
}

impl GitCredentialProvider for TestGitCredentials {
    fn has_token(&self) -> bool {
        self.signed_in
    }

    fn token(&self) -> Result<Secret, String> {
        Ok(Secret::from_text("github-token-12345"))
    }
}

impl CiExecutor for TestCi {
    fn run<'a>(
        &'a self,
        _request: CiRunRequest,
        _sink: Option<&'a dyn crate::EventSink>,
    ) -> BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(std::future::ready(Err(ExecutorError::NotConfigured)))
    }
}

pub(super) struct TestSink;

impl crate::EventSink for TestSink {
    fn on_event(&self, _event: tether_types::CoreEvent) {}
}

struct BackgroundRunner;

impl LinuxRunnerLike for BackgroundRunner {
    fn run(
        &self,
        _request: &RunRequest,
        sink: &mut dyn OutputSink,
        cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        sink.stdout(b"Local: http://localhost:5173/\n");
        while !cancel.is_cancelled() {
            std::thread::park_timeout(Duration::from_millis(1));
        }
        Ok(LinuxRunReport {
            outcome: RunOutcome::Cancelled,
            elapsed: Duration::from_millis(1),
            output_bytes: 32,
            output_truncated: false,
        })
    }
}

struct NetworkBackgroundRunner;

impl LinuxRunnerLike for NetworkBackgroundRunner {
    fn run(
        &self,
        _request: &RunRequest,
        sink: &mut dyn OutputSink,
        cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        sink.stdout(b"npm ERR! code ENOTFOUND\n");
        sink.stdout(b"Local: http://localhost:5222/\n");
        while !cancel.is_cancelled() {
            std::thread::park_timeout(Duration::from_millis(1));
        }
        Ok(LinuxRunReport {
            outcome: RunOutcome::Cancelled,
            elapsed: Duration::from_millis(1),
            output_bytes: 24,
            output_truncated: false,
        })
    }
}

pub(super) struct CaptureEnvironmentRunner {
    pub(super) environments: CapturedEnvironments,
    pub(super) output: Option<String>,
}

type CapturedEnvironments = Arc<Mutex<Vec<Vec<(String, String)>>>>;

impl LinuxRunnerLike for CaptureEnvironmentRunner {
    fn run(
        &self,
        request: &RunRequest,
        sink: &mut dyn OutputSink,
        cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        self.environments
            .lock()
            .unwrap()
            .push(request.extra_env.clone());
        if let Some(output) = &self.output {
            sink.stderr(output.as_bytes());
        }
        if request.timeout.is_none() {
            wait_for_cancel(cancel);
        }
        Ok(LinuxRunReport {
            outcome: if request.timeout.is_none() {
                RunOutcome::Cancelled
            } else {
                RunOutcome::Exited(1)
            },
            elapsed: Duration::from_millis(1),
            output_bytes: 1,
            output_truncated: false,
        })
    }
}

fn wait_for_cancel(cancel: &CancellationToken) {
    while !cancel.is_cancelled() {
        std::thread::park_timeout(Duration::from_millis(1));
    }
}

const FILLER_LINE_BYTES: usize = 1_024;
const FILLER_LINES: usize = 301;

struct NoisyBackgroundRunner;

impl LinuxRunnerLike for NoisyBackgroundRunner {
    fn run(
        &self,
        request: &RunRequest,
        sink: &mut dyn OutputSink,
        cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        let mut capped = tether_linux::CappedOutput::new(sink, request.output_cap_bytes);
        let filler = format!("{}\n", "x".repeat(FILLER_LINE_BYTES - 1));
        for _ in 0..FILLER_LINES {
            capped.stdout(filler.as_bytes());
        }
        capped.stdout(b"Local: http://localhost:5199/\n");
        let output_bytes = capped.sent();
        let output_truncated = capped.truncated();
        while !cancel.is_cancelled() {
            std::thread::park_timeout(Duration::from_millis(1));
        }
        Ok(LinuxRunReport {
            outcome: RunOutcome::Cancelled,
            elapsed: Duration::from_millis(1),
            output_bytes,
            output_truncated,
        })
    }
}

#[test]
fn output_cut_keeps_head_tail_and_exact_omitted_count() {
    let output = format!(
        "{}{}{}",
        "h".repeat(4_000),
        "x".repeat(100_000),
        "t".repeat(12_000)
    );
    let (trimmed, omitted) = trim_output(&output);

    assert_eq!(omitted, 100_000);
    assert!(trimmed.starts_with(&"h".repeat(4_000)));
    assert!(trimmed.contains("[... 100000 characters omitted ...]"));
    assert!(trimmed.ends_with(&"t".repeat(12_000)));
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn user_arguments_follow_the_pack_prefix_without_losing_any() {
    let prefix = strings(&["python", "-I"]);
    let typed = strings(&["python", "-m", "pytest", "-q"]);
    assert_eq!(
        append_user_args(prefix, &typed),
        strings(&["python", "-I", "-m", "pytest", "-q"])
    );
}

#[test]
fn a_pack_without_a_prefix_keeps_the_command_as_typed() {
    let typed = strings(&["ls", "-la"]);
    assert_eq!(append_user_args(strings(&["ls"]), &typed), typed);
    assert_eq!(
        append_user_args(strings(&["ls", "--color"]), &strings(&["ls"])),
        strings(&["ls", "--color"])
    );
}

#[test]
fn a_run_target_is_the_bare_command_so_a_saved_rule_names_the_program() {
    let root = std::env::temp_dir().join(format!("tether-run-prepare-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let guard = PathGuard::new(&root).unwrap();
    let tools = RunTools::new(root.join("packs")).unwrap().with_executors(
        None,
        Arc::new(TestCi),
        None,
        Arc::new(|_| false),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"echo hello","executor":"ci"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(call.target, "echo hello");
    assert_eq!(call.display_target(), "[ci] echo hello");
    let rule = rule_for(call.effect, &call.tool, &call.target, call.executor).unwrap();
    assert_eq!(rule.pattern, "echo");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_description_names_executor_choices_and_cross_references() {
    let root = tempfile::tempdir().unwrap();
    let tools = RunTools::new(root.path().join("packs")).unwrap();
    let description = tools.specs()[0].description.clone();

    assert!(description.contains("npm, pip, cargo, git"));
    assert!(description.contains("github_api"));
    assert!(description.contains("web_fetch"));
    assert!(description.len() < 600);
}

#[test]
fn run_no_executor_error_names_linux_and_alternative_tools() {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let tools = RunTools::new(root.path().join("packs")).unwrap();
    let error = tools
        .prepare(
            "run",
            r#"{"command":"npm test"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap_err();

    assert_eq!(
        error,
        "no executor is available for npm test\nNext: ask the person to set up Linux mode in Settings, Executors. For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    );
}

#[test]
fn explicit_sandbox_missing_pack_names_the_pack_setup_step() {
    let root = tempfile::tempdir().unwrap();
    let (tools, guard) = run_tools(root.path());
    let error = tools
        .prepare(
            "run",
            r#"{"command":"python script.py","executor":"sandbox"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap_err();

    assert_eq!(
        error,
        "requested Sandbox executor is unavailable: no verified runtime pack provides python\nNext: use Linux mode for this program, or ask the person to install the runtime pack in Settings, Executors."
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    clippy::excessive_nesting,
    reason = "The status matrix keeps every formatter and parser case together."
)]
fn formatted_run_statuses_round_trip_for_each_executor() {
    let cases = [
        (
            RunStatus::Exited(0),
            serde_json::json!({"_timeout": 30}),
            false,
        ),
        (
            RunStatus::Exited(1),
            serde_json::json!({"_timeout": 30}),
            false,
        ),
        (
            RunStatus::TimedOut,
            serde_json::json!({"_timeout": 30}),
            false,
        ),
        (RunStatus::TimedOut, serde_json::json!({}), false),
        (RunStatus::Cancelled, serde_json::json!({}), false),
        (RunStatus::OutOfMemory, serde_json::json!({}), false),
        (RunStatus::Exited(0), serde_json::json!({}), true),
    ];
    for executor in [
        tether_types::Executor::Sandbox,
        tether_types::Executor::Linux,
        tether_types::Executor::Ci,
    ] {
        for (status, extra, truncated) in &cases {
            let mut payload = serde_json::json!({"command": "echo hello"});
            payload
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            let call = crate::tool_loop::PreparedCall {
                tool: "run".into(),
                effect: if executor == tether_types::Executor::Sandbox {
                    Effect::RunSandbox
                } else {
                    Effect::RunHost
                },
                target: "echo hello".into(),
                executor: Some(executor),
                payload,
            };
            let text = format_result(
                executor,
                &call,
                &RunReport {
                    status: *status,
                    output: "output".into(),
                    duration: Duration::from_millis(123),
                    output_truncated: *truncated,
                },
            );
            let parsed = parse_run_result(&text, false);
            assert_eq!(parsed.executor, Some(executor));
            assert_eq!(parsed.duration_ms, Some(123));
            assert_eq!(
                parsed.outcome,
                match *status {
                    RunStatus::Exited(code) => super::run_support::RunOutcome::Exited(code),
                    RunStatus::TimedOut => super::run_support::RunOutcome::TimedOut,
                    RunStatus::Cancelled => super::run_support::RunOutcome::Cancelled,
                    RunStatus::OutOfMemory => super::run_support::RunOutcome::OutOfMemory,
                }
            );
        }
    }
}

#[test]
fn parser_handles_background_cancelled_denied_and_unknown_results() {
    let background = parse_run_result(
        "process: p1\nport: 5173\nurl: http://127.0.0.1:5173/\noutput:\nready",
        false,
    );
    assert_eq!(background.executor, Some(tether_types::Executor::Linux));
    assert_eq!(
        background.outcome,
        super::run_support::RunOutcome::Background
    );
    assert_eq!(background.duration_ms, None);
    assert_eq!(
        parse_run_result("tool cancelled before execution", true).outcome,
        super::run_support::RunOutcome::Cancelled
    );
    assert_eq!(
        parse_run_result("denied by the user: needs approval", true).outcome,
        super::run_support::RunOutcome::Denied
    );
    assert_eq!(
        parse_run_result("garbage", false).outcome,
        super::run_support::RunOutcome::Unknown
    );
}

fn run_tools(root: &std::path::Path) -> (RunTools, PathGuard) {
    let guard = PathGuard::new(root).unwrap();
    let tools = RunTools::new(root.join("packs")).unwrap().with_executors(
        None,
        Arc::new(TestCi),
        None,
        Arc::new(|_| false),
    );
    (tools, guard)
}

pub(super) fn run_tools_with_runner(
    root: &std::path::Path,
    runner: Arc<dyn LinuxRunnerLike>,
) -> (RunTools, PathGuard) {
    let guard = PathGuard::new(root).unwrap();
    let provider = Arc::new(move || {
        Some(LinuxRunners {
            network_off: Arc::clone(&runner),
            network_on: Arc::clone(&runner),
        })
    });
    let tools = RunTools::new(root.join("packs"))
        .unwrap()
        .with_linux_provider(provider, Arc::new(TestCi), None, Arc::new(|_| false));
    (tools, guard)
}

fn git_auth_tools(
    root: &std::path::Path,
    runner: Arc<dyn LinuxRunnerLike>,
    signed_in: bool,
) -> (RunTools, PathGuard) {
    let guard = PathGuard::new(root).unwrap();
    let network_runner = Arc::clone(&runner);
    let provider = Arc::new(move || {
        Some(LinuxRunners {
            network_off: Arc::clone(&runner),
            network_on: Arc::clone(&network_runner),
        })
    });
    let tools = RunTools::new(root.join("packs"))
        .unwrap()
        .with_linux_provider(provider, Arc::new(TestCi), None, Arc::new(|_| true))
        .with_git_credentials(Arc::new(TestGitCredentials { signed_in }));
    (tools, guard)
}

#[test]
fn git_auth_prepare_accepts_one_approved_command_and_marks_the_login() {
    let root = tempfile::tempdir().unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
    let (tools, guard) = git_auth_tools(root.path(), runner, true);
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(call.effect, Effect::Login);
    assert_eq!(call.executor, Some(tether_types::Executor::Linux));
    assert_eq!(
        call.display_target(),
        "[linux] git push origin main (uses your GitHub login)"
    );
    assert!(!call.payload.to_string().contains("github-token-12345"));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The git_auth refusal matrix keeps every safety case together."
)]
fn git_auth_prepare_refuses_every_unsafe_precondition() {
    let root = tempfile::tempdir().unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
    let (tools, guard) = git_auth_tools(root.path(), runner, true);
    let refusals = [
        (
            r#"{"command":"git push && echo x","git_auth":true}"#,
            "simple git command",
        ),
        (
            r#"{"command":"git status","git_auth":true}"#,
            "does not allow git status",
        ),
        (
            r#"{"command":"git -c x=y push","git_auth":true}"#,
            "options before",
        ),
        (
            r#"{"command":"git push https://example.com/o/r","git_auth":true}"#,
            "only allows",
        ),
        (
            r#"{"command":"git push git@example.com:o/r","git_auth":true}"#,
            "scp-style",
        ),
        (
            r#"{"command":"git push","git_auth":true,"background":true}"#,
            "background",
        ),
        (
            r#"{"command":"git push","git_auth":true,"executor":"sandbox"}"#,
            "executor linux",
        ),
    ];
    for (arguments, expected) in refusals {
        let error = tools
            .prepare("run", arguments, &PrepareContext { guard: &guard })
            .unwrap_err();
        assert!(error.contains(expected), "{arguments}: {error}");
    }
    for option in [
        "-c",
        "--config",
        "--config-env",
        "--exec-path",
        "--upload-pack",
        "--receive-pack",
        "--exec",
        "--ssh-command",
        "--git-dir",
        "--work-tree",
        "--namespace",
        "--template",
    ] {
        let arguments = format!(r#"{{"command":"git push {option}=x","git_auth":true}}"#);
        let error = tools
            .prepare("run", &arguments, &PrepareContext { guard: &guard })
            .unwrap_err();
        assert!(error.contains(option), "{arguments}: {error}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The git_auth readiness matrix keeps each precondition assertion together."
)]
fn git_auth_prepare_checks_network_readiness_and_sign_in() {
    let root = tempfile::tempdir().unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
    let guard = PathGuard::new(root.path()).unwrap();
    let provider_runner = Arc::clone(&runner);
    let provider = Arc::new(move || {
        Some(LinuxRunners {
            network_off: Arc::clone(&provider_runner),
            network_on: Arc::clone(&provider_runner),
        })
    });
    let offline = RunTools::new(root.path().join("packs"))
        .unwrap()
        .with_linux_provider(provider, Arc::new(TestCi), None, Arc::new(|_| false))
        .with_git_credentials(Arc::new(TestGitCredentials { signed_in: true }));
    assert!(
        offline
            .prepare(
                "run",
                r#"{"command":"git pull","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .unwrap_err()
            .contains("network access is off")
    );

    let not_ready = RunTools::new(root.path().join("packs"))
        .unwrap()
        .with_linux_provider(
            Arc::new(|| None),
            Arc::new(TestCi),
            None,
            Arc::new(|_| true),
        )
        .with_git_credentials(Arc::new(TestGitCredentials { signed_in: true }));
    assert!(
        not_ready
            .prepare(
                "run",
                r#"{"command":"git pull","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .unwrap_err()
            .contains("Linux mode is not set up")
    );

    let (not_signed_in, guard) = git_auth_tools(root.path(), runner, false);
    assert!(
        not_signed_in
            .prepare(
                "run",
                r#"{"command":"git pull","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .unwrap_err()
            .contains("Sign in to GitHub in Settings first")
    );
}

pub(super) fn env_value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
    environment
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

pub(super) fn assert_git_environment(
    environment: &[(String, String)],
    identity: Option<(&str, &str)>,
) {
    assert_eq!(env_value(environment, "GIT_TERMINAL_PROMPT"), Some("0"));
    assert_eq!(env_value(environment, "GIT_CONFIG_COUNT"), Some("1"));
    assert_eq!(
        env_value(environment, "GIT_CONFIG_KEY_0"),
        Some("safe.directory")
    );
    assert_eq!(
        env_value(environment, "GIT_CONFIG_VALUE_0"),
        Some("/workspace")
    );
    match identity {
        Some((name, email)) => {
            assert_eq!(env_value(environment, "GIT_AUTHOR_NAME"), Some(name));
            assert_eq!(env_value(environment, "GIT_AUTHOR_EMAIL"), Some(email));
            assert_eq!(env_value(environment, "GIT_COMMITTER_NAME"), Some(name));
            assert_eq!(env_value(environment, "GIT_COMMITTER_EMAIL"), Some(email));
        }
        None => assert!(env_value(environment, "GIT_AUTHOR_NAME").is_none()),
    }
    assert!(
        environment
            .iter()
            .all(|(name, _)| !name.contains("TOKEN") && !name.contains("PASSWORD"))
    );
}

fn live_run_tools(ready: Arc<Mutex<bool>>) -> (RunTools, PathGuard) {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let provider = Arc::new(move || {
        if !*ready.lock().unwrap() {
            return None;
        }
        let runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
        Some(LinuxRunners {
            network_off: Arc::clone(&runner),
            network_on: runner,
        })
    });
    let tools = RunTools::new(root.path().join("packs"))
        .unwrap()
        .with_linux_provider(
            provider,
            Arc::new(crate::executors::NotConfigured),
            None,
            Arc::new(|_| false),
        );
    (tools, guard)
}

#[test]
fn run_reads_linux_readiness_before_each_route() {
    let ready = Arc::new(Mutex::new(false));
    let (tools, guard) = live_run_tools(Arc::clone(&ready));
    let args = r#"{"command":"npm test"}"#;
    assert_eq!(
        tools
            .prepare("run", args, &PrepareContext { guard: &guard })
            .unwrap_err(),
        "no executor is available for npm test\nNext: ask the person to set up Linux mode in Settings, Executors. For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    );

    *ready.lock().unwrap() = true;
    let call = tools
        .prepare("run", args, &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(call.executor, Some(tether_types::Executor::Linux));
}

#[test]
fn run_stops_using_linux_when_readiness_is_lost() {
    let ready = Arc::new(Mutex::new(true));
    let (tools, guard) = live_run_tools(Arc::clone(&ready));
    let args = r#"{"command":"npm test"}"#;
    let call = tools
        .prepare("run", args, &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(call.executor, Some(tether_types::Executor::Linux));

    *ready.lock().unwrap() = false;
    assert_eq!(
        tools
            .prepare("run", args, &PrepareContext { guard: &guard })
            .unwrap_err(),
        "no executor is available for npm test\nNext: ask the person to set up Linux mode in Settings, Executors. For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    );
}

#[test]
fn linux_runner_cache_is_dropped_when_readiness_is_lost() {
    let state = Arc::new(Mutex::new(1_u8));
    let first_runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
    let second_runner: Arc<dyn LinuxRunnerLike> = Arc::new(BackgroundRunner);
    let provider_state = Arc::clone(&state);
    let first = Arc::clone(&first_runner);
    let second = Arc::clone(&second_runner);
    let provider = Arc::new(move || {
        let generation = *provider_state.lock().unwrap();
        let runner = match generation {
            1 => Arc::clone(&first),
            2 => Arc::clone(&second),
            _ => return None,
        };
        Some(LinuxRunners {
            network_off: Arc::clone(&runner),
            network_on: runner,
        })
    });
    let root = tempfile::tempdir().unwrap();
    let tools = RunTools::new(root.path().join("packs"))
        .unwrap()
        .with_linux_provider(
            provider,
            Arc::new(crate::executors::NotConfigured),
            None,
            Arc::new(|_| false),
        );

    let cached = tools.current_linux_runners().unwrap();
    *state.lock().unwrap() = 0;
    assert!(tools.current_linux_runners().is_none());
    *state.lock().unwrap() = 2;
    let refreshed = tools.current_linux_runners().unwrap();
    assert!(Arc::ptr_eq(&cached.network_off, &first_runner));
    assert!(Arc::ptr_eq(&refreshed.network_off, &second_runner));
}

#[test]
fn run_cwd_normalizes_the_root_and_clean_relative_folders() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("web")).unwrap();
    let (tools, guard) = run_tools(root.path());
    for (cwd, expected) in [(".", ""), ("", ""), ("./web", "web"), ("web/", "web")] {
        let args = serde_json::json!({"command": "echo hello", "executor": "ci", "cwd": cwd});
        let call = tools
            .prepare("run", &args.to_string(), &PrepareContext { guard: &guard })
            .unwrap();
        assert_eq!(call.payload["_cwd"].as_str(), Some(expected), "cwd {cwd:?}");
    }
}

#[test]
fn run_cwd_rejects_escapes_and_absolute_paths() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("web")).unwrap();
    let (tools, guard) = run_tools(root.path());
    for cwd in ["..", "/etc", "web/../..", "../web"] {
        let args = serde_json::json!({"command": "echo hello", "executor": "ci", "cwd": cwd});
        let error = tools
            .prepare("run", &args.to_string(), &PrepareContext { guard: &guard })
            .unwrap_err();
        assert_eq!(error, "cwd must stay inside the workspace", "cwd {cwd:?}");
    }
}

#[test]
fn background_runs_refuse_sandbox_and_ci_with_the_same_error() {
    let root = tempfile::tempdir().unwrap();
    let (tools, guard) = run_tools(root.path());
    for executor in ["sandbox", "ci"] {
        let args = serde_json::json!({
            "command": "npm run dev",
            "executor": executor,
            "background": true
        });
        assert_eq!(
            tools
                .prepare("run", &args.to_string(), &PrepareContext { guard: &guard })
                .unwrap_err(),
            "background runs need Linux mode\nNext: background runs need Linux mode. Ask the person to set it up, or run the command in the foreground if it ends by itself."
        );
    }
}

#[tokio::test]
async fn background_run_returns_process_id_and_loopback_url() {
    let root = tempfile::tempdir().unwrap();
    let sink: Arc<dyn crate::EventSink> = Arc::new(TestSink);
    let manager = Arc::new(BackgroundProcesses::new(
        tether_types::SessionId::new("session"),
        sink,
    ));
    let (mut tools, guard) = run_tools_with_runner(root.path(), Arc::new(BackgroundRunner));
    tools.background = Some(Arc::clone(&manager));
    let call = tools
        .prepare(
            "run",
            r#"{"command":"npm run dev","executor":"linux","background":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    let output: ToolOutput = tools
        .execute(
            call,
            ExecuteContext {
                session_id: &tether_types::SessionId::new("session"),
                tool_call_id: &tether_types::ToolCallId::new("call"),
                cancel: CancellationToken::new(),
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap();
    assert!(output.text.contains("process: p1"));
    assert!(output.text.contains("url: http://127.0.0.1:5173/"));
    manager.shutdown();
}

#[tokio::test]
async fn background_run_forwards_logs_after_the_output_cap() {
    let root = tempfile::tempdir().unwrap();
    let sink: Arc<dyn crate::EventSink> = Arc::new(TestSink);
    let manager = Arc::new(BackgroundProcesses::new(
        tether_types::SessionId::new("session"),
        sink,
    ));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(NoisyBackgroundRunner);
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    tools.background = Some(Arc::clone(&manager));
    let call = tools
        .prepare(
            "run",
            r#"{"command":"npm run dev","executor":"linux","background":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    let output = tools
        .execute(
            call,
            ExecuteContext {
                session_id: &tether_types::SessionId::new("session"),
                tool_call_id: &tether_types::ToolCallId::new("call"),
                cancel: CancellationToken::new(),
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap();

    let logs = manager.logs("p1", 1).unwrap();
    assert!(logs.ends_with("Local: http://localhost:5199/"));
    assert_eq!(manager.list().unwrap()[0].port, Some(5199));
    assert!(output.text.contains("url: http://127.0.0.1:5199/"));
    manager.shutdown();
}

#[tokio::test]
async fn background_run_adds_the_network_next_step_to_initial_output() {
    let root = tempfile::tempdir().unwrap();
    let sink: Arc<dyn crate::EventSink> = Arc::new(TestSink);
    let manager = Arc::new(BackgroundProcesses::new(
        tether_types::SessionId::new("session"),
        sink,
    ));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(NetworkBackgroundRunner);
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    tools.background = Some(Arc::clone(&manager));
    let call = tools
        .prepare(
            "run",
            r#"{"command":"npm install","executor":"linux","background":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    let output = tools
        .execute(
            call,
            ExecuteContext {
                session_id: &tether_types::SessionId::new("session"),
                tool_call_id: &tether_types::ToolCallId::new("call"),
                cancel: CancellationToken::new(),
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap();

    assert!(output.text.contains("Next: the project network is off."));
    manager.shutdown();
}
