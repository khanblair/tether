use std::sync::Arc;
use std::time::Duration;

use super::super::{BackgroundProcesses, LinuxRunnerLike};
use super::run_tests::{BackgroundRunner, TestSink, run_tools, run_tools_with_runner};
use crate::tool_loop::{ExecuteContext, PrepareContext, ToolHandler, ToolOutput};
use tether_linux::{LinuxError, LinuxRunReport, OutputSink, RunOutcome, RunRequest};
use tokio_util::sync::CancellationToken;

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
