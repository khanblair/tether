use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tether_types::{CiJob, CoreEvent, ProjectId, SessionId, ToolCallId};
use tokio_util::sync::CancellationToken;

use super::{CiLogResult, CiLogsRequest, CiRunService, CiTools};
use crate::executors::{CiRunRequest, ExecutorError, RunReport, RunStatus};
use crate::{BoxFuture, ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};

struct ProgressService {
    progress: Vec<CoreEvent>,
    result: Result<RunReport, String>,
}

impl CiRunService for ProgressService {
    fn run<'a>(
        &'a self,
        request: CiRunRequest,
        _setup: Option<String>,
        sink: Option<&'a dyn crate::EventSink>,
    ) -> BoxFuture<'a, Result<RunReport, ExecutorError>> {
        self.emit_progress(&request, sink);
        let result = self.result.clone();
        Box::pin(async move { result.map_err(ExecutorError::Failed) })
    }

    fn logs(&self, _request: CiLogsRequest) -> BoxFuture<'_, Result<CiLogResult, String>> {
        Box::pin(async {
            Ok(CiLogResult {
                text: String::new(),
                failures: Vec::new(),
            })
        })
    }
}

impl ProgressService {
    fn emit_progress(&self, request: &CiRunRequest, sink: Option<&dyn crate::EventSink>) {
        if request.cancel.is_cancelled() {
            return;
        }
        let Some(sink) = sink else {
            return;
        };
        for event in self.progress.iter().cloned() {
            sink.on_event(with_request_ids(
                event,
                &request.session_id,
                &request.tool_call_id,
            ));
        }
    }
}

fn with_request_ids(
    event: CoreEvent,
    session_id: &SessionId,
    tool_call_id: &ToolCallId,
) -> CoreEvent {
    match event {
        CoreEvent::CiRunProgress {
            run_id,
            status,
            conclusion,
            elapsed_ms,
            attempt,
            jobs,
            ..
        } => CoreEvent::CiRunProgress {
            session_id: session_id.clone(),
            tool_call_id: tool_call_id.clone(),
            run_id,
            status,
            conclusion,
            elapsed_ms,
            attempt,
            jobs,
        },
        event => event,
    }
}

struct EventRecorder(Arc<Mutex<Vec<CoreEvent>>>);

impl crate::EventSink for EventRecorder {
    fn on_event(&self, event: CoreEvent) {
        self.0.lock().expect("event lock").push(event);
    }
}

fn prepared(handler: &CiTools) -> PreparedCall {
    let root = tempfile::tempdir().expect("workspace");
    let guard = tether_workspace::PathGuard::new(root.path()).expect("guard");
    let call = handler
        .prepare(
            "ci_run",
            r#"{"command":"cargo test"}"#,
            &PrepareContext { guard: &guard },
        )
        .expect("prepare");
    std::mem::forget(root);
    call
}

async fn execute_with(
    handler: &CiTools,
    call: PreparedCall,
    cancel: CancellationToken,
    sink: Option<&dyn crate::EventSink>,
) -> Result<ToolOutput, String> {
    let root = tempfile::tempdir().expect("workspace");
    let guard = tether_workspace::PathGuard::new(root.path()).expect("guard");
    let session = SessionId::new("session");
    let call_id = ToolCallId::new("call");
    let mut before_edit = |_paths: &[PathBuf]| Ok(());
    handler
        .execute(
            call,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &call_id,
                cancel,
                sink,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
}

fn progress_event(status: &str, attempt: u32) -> CoreEvent {
    CoreEvent::CiRunProgress {
        session_id: SessionId::new("service-session"),
        tool_call_id: ToolCallId::new("service-call"),
        run_id: 42,
        status: status.into(),
        conclusion: None,
        elapsed_ms: u64::from(attempt),
        attempt,
        jobs: vec![CiJob {
            name: format!("job-{attempt}"),
            status: status.into(),
            conclusion: None,
        }],
    }
}

fn successful_report() -> RunReport {
    RunReport {
        status: RunStatus::Exited(0),
        output: "done".into(),
        duration: std::time::Duration::from_secs(1),
        output_truncated: false,
    }
}

#[tokio::test]
async fn ci_run_progress_reaches_transcript_in_poll_order_with_call_ids() {
    let service = Arc::new(ProgressService {
        progress: vec![
            progress_event("queued", 1),
            progress_event("in_progress", 2),
            progress_event("completed", 3),
        ],
        result: Ok(successful_report()),
    });
    let handler = CiTools::new(service, ProjectId::new("project"), "main".into());
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = EventRecorder(Arc::clone(&events));

    execute_with(
        &handler,
        prepared(&handler),
        CancellationToken::new(),
        Some(&sink),
    )
    .await
    .expect("run");

    assert_eq!(progress_ids_and_statuses(&events), expected_progress());
}

fn progress_ids_and_statuses(
    events: &Arc<Mutex<Vec<CoreEvent>>>,
) -> Vec<(SessionId, ToolCallId, String)> {
    events
        .lock()
        .expect("event lock")
        .iter()
        .filter_map(|event| match event {
            CoreEvent::CiRunProgress {
                session_id,
                tool_call_id,
                status,
                ..
            } => Some((session_id.clone(), tool_call_id.clone(), status.clone())),
            _ => None,
        })
        .collect()
}

fn expected_progress() -> Vec<(SessionId, ToolCallId, String)> {
    ["queued", "in_progress", "completed"]
        .into_iter()
        .map(|status| {
            (
                SessionId::new("session"),
                ToolCallId::new("call"),
                status.into(),
            )
        })
        .collect()
}

#[tokio::test]
async fn cancelled_ci_run_stops_before_progress_and_returns_the_service_result() {
    let service = Arc::new(ProgressService {
        progress: vec![progress_event("queued", 1)],
        result: Ok(successful_report()),
    });
    let handler = CiTools::new(service, ProjectId::new("project"), "main".into());
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = EventRecorder(Arc::clone(&events));
    let cancel = CancellationToken::new();
    cancel.cancel();

    execute_with(&handler, prepared(&handler), cancel, Some(&sink))
        .await
        .expect("cancelled service result");

    assert!(events.lock().expect("event lock").is_empty());
}

#[tokio::test]
async fn failing_ci_poll_emits_no_progress_and_returns_the_tool_error() {
    let service = Arc::new(ProgressService {
        progress: Vec::new(),
        result: Err("poll failed".into()),
    });
    let handler = CiTools::new(service, ProjectId::new("project"), "main".into());
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = EventRecorder(Arc::clone(&events));

    let error = execute_with(
        &handler,
        prepared(&handler),
        CancellationToken::new(),
        Some(&sink),
    )
    .await
    .expect_err("poll failure");

    assert_eq!(error, "executor error: poll failed");
    assert!(events.lock().expect("event lock").is_empty());
}
