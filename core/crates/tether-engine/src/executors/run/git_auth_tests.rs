use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use super::{GitCredentialProvider, LinuxRunners, RunTools};
use crate::executors::{CiExecutor, CiRunRequest, ExecutorError, LinuxRunnerLike, RunReport};
use crate::tool_loop::{ExecuteContext, PrepareContext, ToolHandler};
use tether_linux::{
    GuestEnvironment, LinuxError, LinuxRunReport, OutputSink, RunCommand, RunRequest,
};
use tether_secrets::Secret;
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

struct TestCi;

impl CiExecutor for TestCi {
    fn run<'a>(
        &'a self,
        _request: CiRunRequest,
        _sink: Option<&'a dyn crate::EventSink>,
    ) -> tether_providers::BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(std::future::ready(Err(ExecutorError::NotConfigured)))
    }
}

struct CountingCredentials {
    reads: Arc<AtomicUsize>,
}

impl GitCredentialProvider for CountingCredentials {
    fn has_token(&self) -> bool {
        true
    }

    fn token(&self) -> Result<Secret, String> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(Secret::from_text("github-token-12345"))
    }
}

struct CaptureRunner {
    requests: Arc<Mutex<Vec<RunRequest>>>,
}

impl LinuxRunnerLike for CaptureRunner {
    fn run(
        &self,
        request: &RunRequest,
        _sink: &mut dyn OutputSink,
        _cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(LinuxRunReport {
            outcome: tether_linux::RunOutcome::Exited(0),
            elapsed: std::time::Duration::from_millis(1),
            output_bytes: 0,
            output_truncated: false,
        })
    }
}

fn tools(
    root: &std::path::Path,
    runner: Arc<dyn LinuxRunnerLike>,
    credentials: Arc<dyn GitCredentialProvider>,
    baseline: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
) -> (RunTools, PathGuard) {
    let guard = PathGuard::new(root).unwrap();
    let runners = LinuxRunners {
        network_off: Arc::clone(&runner),
        network_on: runner,
    };
    let tools = RunTools::new(root.join("packs"))
        .unwrap()
        .with_linux_provider(
            Arc::new(move || Some(runners.clone())),
            Arc::new(TestCi),
            None,
            Arc::new(|_| true),
        )
        .with_git_credentials(credentials)
        .with_git_baseline(baseline);
    (tools, guard)
}

async fn execute(
    tools: &RunTools,
    call: crate::tool_loop::PreparedCall,
    guard: &PathGuard,
) -> Result<(), String> {
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    tools
        .execute(
            call,
            ExecuteContext {
                session_id: &tether_types::SessionId::new("session"),
                tool_call_id: &tether_types::ToolCallId::new("call"),
                cancel: CancellationToken::new(),
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .map(|_| ())
}

#[tokio::test]
async fn baseline_failure_does_not_read_the_token() {
    let root = tempfile::tempdir().unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::clone(&reads),
        }),
        Arc::new(|| Err("changed".into())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let error = execute(&tools, call, &guard).await.unwrap_err();
    assert!(error.contains("Linux mode's git or its libraries were changed"));
    assert_eq!(reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn authenticated_runs_use_absolute_git_and_git_auth_environment() {
    let root = tempfile::tempdir().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::clone(&requests),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push --force-with-lease origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, call, &guard).await.unwrap();
    let request = requests.lock().unwrap().pop().unwrap();
    assert_eq!(
        request.command,
        RunCommand::Argv(vec![
            "/usr/bin/git".into(),
            "push".into(),
            "--force-with-lease".into(),
            "origin".into(),
            "main".into(),
        ])
    );
    assert_eq!(request.environment, GuestEnvironment::GitAuth);
}
