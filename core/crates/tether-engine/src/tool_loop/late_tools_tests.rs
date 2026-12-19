use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent, ToolSpec,
};
use tether_store::{BlobStore, Store};
use tether_types::{CoreError, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{ToolHandler, ToolLoop, ToolLoopContext, ToolLoopResult};
use crate::permissions::Effect;
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolOutput};

struct LateHandler {
    activated: Arc<AtomicBool>,
    late_executed: Arc<AtomicBool>,
}

impl ToolHandler for LateHandler {
    fn specs(&self) -> Vec<ToolSpec> {
        if self.activated.load(Ordering::Relaxed) {
            vec![tool_spec("late_tool")]
        } else {
            Vec::new()
        }
    }

    fn serves(&self, name: &str) -> bool {
        name == "late_probe" || (name == "late_tool" && self.activated.load(Ordering::Relaxed))
    }

    fn prepare(
        &self,
        name: &str,
        _args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        Ok(PreparedCall {
            tool: name.into(),
            effect: Effect::Internal,
            target: name.into(),
            executor: None,
            payload: serde_json::Value::Null,
        })
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        if call.tool == "late_probe" {
            self.activated.store(true, Ordering::Relaxed);
        }
        if call.tool == "late_tool" {
            self.late_executed.store(true, Ordering::Relaxed);
        }
        Box::pin(async move { Ok(ToolOutput { text: call.tool }) })
    }
}

#[derive(Default)]
struct LateProvider {
    step: AtomicUsize,
    tool_names: Mutex<Vec<Vec<String>>>,
}

impl ChatProvider for LateProvider {
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let step = self.step.fetch_add(1, Ordering::Relaxed);
            self.tool_names
                .lock()
                .unwrap()
                .push(request.tools.iter().map(|spec| spec.name.clone()).collect());
            send_step(&events, step).await
        })
    }
}

fn tool_spec(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: "late tool".into(),
        input_schema_json: "{}".into(),
    }
}

async fn send_step(events: &mpsc::Sender<StreamEvent>, step: usize) -> Result<(), ProviderError> {
    match step {
        0 => send_tool(events, "late_probe", step).await,
        1 => send_tool(events, "late_tool", step).await,
        _ => send_text(events, "Done").await,
    }
}

async fn send_tool(
    events: &mpsc::Sender<StreamEvent>,
    name: &str,
    step: usize,
) -> Result<(), ProviderError> {
    let id = ToolCallId::new(format!("call-{step}"));
    events
        .send(StreamEvent::ToolCallStarted {
            id: id.clone(),
            name: name.into(),
        })
        .await
        .map_err(|_| ProviderError::Cancelled)?;
    events
        .send(StreamEvent::ToolCallArgsDelta {
            id: id.clone(),
            json_fragment: "{}".into(),
        })
        .await
        .map_err(|_| ProviderError::Cancelled)?;
    events
        .send(StreamEvent::ToolCallFinished { id })
        .await
        .map_err(|_| ProviderError::Cancelled)?;
    events
        .send(StreamEvent::Finished {
            stop_reason: StopReason::ToolUse,
        })
        .await
        .map_err(|_| ProviderError::Cancelled)
}

async fn send_text(events: &mpsc::Sender<StreamEvent>, text: &str) -> Result<(), ProviderError> {
    events
        .send(StreamEvent::TextDelta { text: text.into() })
        .await
        .map_err(|_| ProviderError::Cancelled)?;
    events
        .send(StreamEvent::Finished {
            stop_reason: StopReason::EndTurn,
        })
        .await
        .map_err(|_| ProviderError::Cancelled)
}

fn fixture(root: &Path) -> (Store, BlobStore, SessionId) {
    let workspace = root.join("workspace");
    fs::create_dir(&workspace).unwrap();
    let database = root.join("store.db");
    drop(Store::open(&database).unwrap());
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('project', 'fixture', 'fixture', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('fixture', 'project', 'openai', 'fixture', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
    let store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.join("blobs")).unwrap();
    (store, blobs, SessionId::new("fixture"))
}

async fn run_fixture(
    loop_runner: &ToolLoop,
    provider: Arc<LateProvider>,
    store: &mut Store,
    blobs: &BlobStore,
    session_id: &SessionId,
) -> Result<ToolLoopResult, CoreError> {
    let approve = |_: &str, _: &str| true;
    let mut context = ToolLoopContext {
        session_id,
        store,
        blobs,
        cancel: CancellationToken::new(),
        approver: &approve,
        mode: &super::ask_mode,
        sink: None,
    };
    loop_runner
        .run(
            provider as Arc<dyn ChatProvider>,
            ChatRequest {
                model_id: "fixture".into(),
                system: String::new(),
                messages: Vec::new(),
                tools: Vec::new(),
                max_output_tokens: 100,
                reasoning: None,
            },
            &mut context,
        )
        .await
}

#[tokio::test]
async fn each_exchange_sends_the_handler_specs_current_at_that_point() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    let (mut store, blobs, session_id) = fixture(root.path());
    let activated = Arc::new(AtomicBool::new(false));
    let late_executed = Arc::new(AtomicBool::new(false));
    let handler = Arc::new(LateHandler {
        activated: Arc::clone(&activated),
        late_executed: Arc::clone(&late_executed),
    });
    let loop_runner =
        ToolLoop::with_handlers(PathGuard::new(&workspace).unwrap(), vec![handler]).unwrap();
    let provider = Arc::new(LateProvider::default());
    let result = run_fixture(
        &loop_runner,
        Arc::clone(&provider),
        &mut store,
        &blobs,
        &session_id,
    )
    .await
    .unwrap();
    assert_eq!(result.final_text, "Done");
    assert!(activated.load(Ordering::Relaxed));
    assert!(late_executed.load(Ordering::Relaxed));
    let requests = provider.tool_names.lock().unwrap();
    assert!(!requests[0].iter().any(|name| name == "late_tool"));
    assert!(requests[1].iter().any(|name| name == "late_tool"));
}
