use std::fs;
use std::sync::{Arc, Mutex};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::{BlobStore, Store};
use tether_types::{CoreEvent, MessagePart, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::tests::send;
use super::{ToolLoop, ToolLoopContext};

#[derive(Default)]
struct PrefixedReadScript(Mutex<usize>);

impl PrefixedReadScript {
    fn next_step(&self) -> usize {
        let mut count = self.0.lock().unwrap();
        let step = *count;
        *count += 1;
        step
    }
}

impl ChatProvider for PrefixedReadScript {
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let step = self.next_step();
            assert!(step < 2);
            send_prefixed_step(step, request, &events).await?;
            Ok(())
        })
    }
}

async fn send_prefixed_step(
    step: usize,
    request: &ChatRequest,
    events: &mpsc::Sender<StreamEvent>,
) -> Result<(), ProviderError> {
    if step == 0 {
        send_prefixed_read_call(events).await
    } else {
        assert!(has_old_tool_result(request));
        send_final_answer(events).await
    }
}

async fn send_prefixed_read_call(events: &mpsc::Sender<StreamEvent>) -> Result<(), ProviderError> {
    let id = ToolCallId::new("prefixed-read");
    send(
        events,
        StreamEvent::ToolCallStarted {
            id: id.clone(),
            name: "local:read_file".into(),
        },
    )
    .await?;
    send(
        events,
        StreamEvent::ToolCallArgsDelta {
            id: id.clone(),
            json_fragment: r#"{"path":"note.txt"}"#.into(),
        },
    )
    .await?;
    send(events, StreamEvent::ToolCallFinished { id }).await?;
    send(
        events,
        StreamEvent::Finished {
            stop_reason: StopReason::ToolUse,
        },
    )
    .await
}

async fn send_final_answer(events: &mpsc::Sender<StreamEvent>) -> Result<(), ProviderError> {
    send(
        events,
        StreamEvent::TextDelta {
            text: "Done".into(),
        },
    )
    .await?;
    send(
        events,
        StreamEvent::Finished {
            stop_reason: StopReason::EndTurn,
        },
    )
    .await
}

fn has_old_tool_result(request: &ChatRequest) -> bool {
    request
        .messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .any(|part| matches!(part, MessagePart::ToolResult { text, .. } if text.contains("old")))
}

struct ToolNameSink(Arc<Mutex<Vec<String>>>);

impl crate::EventSink for ToolNameSink {
    fn on_event(&self, event: CoreEvent) {
        if let CoreEvent::ToolProposed { tool, .. } = event {
            self.0.lock().unwrap().push(tool);
        }
    }
}

fn prefixed_tool_fixture() -> (tempfile::TempDir, Store, BlobStore, SessionId, ToolLoop) {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    fs::write(workspace.join("note.txt"), "old\n").unwrap();
    let database = root.path().join("store.db");
    drop(Store::open(&database).unwrap());
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('project', 'fixture', 'fixture', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('fixture', 'project', 'openai', 'fixture', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
    drop(connection);
    let store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let id = SessionId::new("fixture");
    let loop_runner = ToolLoop::new(PathGuard::new(&workspace).unwrap());
    (root, store, blobs, id, loop_runner)
}

#[tokio::test]
async fn prefixed_tool_calls_run_and_save_the_canonical_name() {
    let (_root, mut store, blobs, id, loop_runner) = prefixed_tool_fixture();
    let proposed = Arc::new(Mutex::new(Vec::new()));
    let sink = ToolNameSink(Arc::clone(&proposed));
    let approve = |_: &str, _: &str| true;
    let mut context = ToolLoopContext {
        session_id: &id,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approve,
        mode: &super::ask_mode,
        sink: Some(&sink),
    };

    let result = loop_runner
        .run(
            Arc::new(PrefixedReadScript::default()),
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
        .unwrap();
    drop(context);

    assert_eq!(result.final_text, "Done");
    assert!(result.messages.iter().any(|message| {
        message.parts.iter().any(
            |part| matches!(part, MessagePart::ToolResult { text, .. } if text.contains("old")),
        )
    }));
    let saved = store.messages(&id).unwrap();
    assert!(saved.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::ToolCall { tool, .. } if tool == "read_file"))
    }));
    assert_eq!(proposed.lock().unwrap().as_slice(), ["read_file"]);
}
