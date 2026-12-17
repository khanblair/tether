use std::fs;
use std::sync::{Arc, Mutex};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::{BlobStore, Store};
use tether_types::{CoreError, CoreEvent, MessagePart, Role, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{ToolLoop, ToolLoopContext};

struct ProposalSink(Arc<Mutex<Vec<&'static str>>>);

impl crate::EventSink for ProposalSink {
    fn on_event(&self, event: CoreEvent) {
        if matches!(event, CoreEvent::ToolProposed { tool, target, .. } if tool == "edit_file" && target == "note.txt")
        {
            self.0.lock().unwrap().push("proposed");
        }
    }
}

#[derive(Default)]
struct Script(Mutex<usize>);

impl ChatProvider for Script {
    #[expect(
        clippy::too_many_lines,
        clippy::excessive_nesting,
        reason = "the scripted provider checks each exchange in order"
    )]
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let step = {
                let mut count = self.0.lock().unwrap();
                let step = *count;
                *count += 1;
                step
            };
            assert_eq!(request.messages.len(), step * 2);
            assert_eq!(request.tools.len(), 10);
            if step > 0 {
                assert!(matches!(
                    &request.messages[0].parts[0],
                    MessagePart::Thinking { text } if text == "reasoning"
                ));
            }
            let calls = [
                ("list_dir", "{}"),
                ("read_file", r#"{"path":"note.txt"}"#),
                ("grep", r#"{"pattern":"old"}"#),
                (
                    "edit_file",
                    r#"{"path":"note.txt","old":"old","new":"new"}"#,
                ),
                ("read_file", r#"{"path":"note.txt"}"#),
            ];
            if let Some((name, args)) = calls.get(step) {
                if step == 0 {
                    send(
                        &events,
                        StreamEvent::ThinkingDelta {
                            text: "reasoning".into(),
                        },
                    )
                    .await?;
                }
                let id = ToolCallId::new(format!("call-{step}"));
                send(
                    &events,
                    StreamEvent::ToolCallStarted {
                        id: id.clone(),
                        name: (*name).into(),
                    },
                )
                .await?;
                for fragment in args.as_bytes().chunks(3) {
                    send(
                        &events,
                        StreamEvent::ToolCallArgsDelta {
                            id: id.clone(),
                            json_fragment: String::from_utf8(fragment.to_vec()).unwrap(),
                        },
                    )
                    .await?;
                }
                send(&events, StreamEvent::ToolCallFinished { id }).await?;
                send(
                    &events,
                    StreamEvent::Finished {
                        stop_reason: StopReason::ToolUse,
                    },
                )
                .await?;
            } else {
                assert_eq!(step, 5);
                assert!(request.messages.last().unwrap().parts.iter().any(|part| {
                    matches!(part, MessagePart::ToolResult { text, .. } if text.contains("new"))
                }));
                send(
                    &events,
                    StreamEvent::TextDelta {
                        text: "Done".into(),
                    },
                )
                .await?;
                send(
                    &events,
                    StreamEvent::Finished {
                        stop_reason: StopReason::EndTurn,
                    },
                )
                .await?;
            }
            Ok(())
        })
    }
}

#[derive(Default)]
struct EndlessListScript(Mutex<usize>);

impl EndlessListScript {
    fn next_step(&self) -> usize {
        let mut count = self.0.lock().unwrap();
        *count += 1;
        *count
    }
}

impl ChatProvider for EndlessListScript {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let step = self.next_step();
            let id = ToolCallId::new(format!("call-{step}"));
            send(
                &events,
                StreamEvent::ToolCallStarted {
                    id: id.clone(),
                    name: "list_dir".into(),
                },
            )
            .await?;
            send(
                &events,
                StreamEvent::ToolCallArgsDelta {
                    id: id.clone(),
                    json_fragment: "{}".into(),
                },
            )
            .await?;
            send(&events, StreamEvent::ToolCallFinished { id }).await?;
            send(
                &events,
                StreamEvent::Finished {
                    stop_reason: StopReason::ToolUse,
                },
            )
            .await
        })
    }
}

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

async fn send(events: &mpsc::Sender<StreamEvent>, event: StreamEvent) -> Result<(), ProviderError> {
    events
        .send(event)
        .await
        .map_err(|_| ProviderError::Cancelled)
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

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "the five-step fixture asserts persistence and the prior edit snapshot"
)]
async fn five_step_read_and_edit_fixture_completes() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    fs::write(workspace.join("note.txt"), "old\n").unwrap();
    let database = root.path().join("store.db");
    drop(Store::open(&database).unwrap());
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection.execute_batch("INSERT INTO projects (id, name, path, created_at) VALUES ('project', 'fixture', 'fixture', 1);
        INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
        VALUES ('fixture', 'project', 'openai', 'fixture', 'ask', 'idle', 1, 1);").unwrap();
    drop(connection);
    let mut store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let id = SessionId::new("fixture");
    let loop_runner = ToolLoop::new(PathGuard::new(&workspace).unwrap());
    let approvals = Arc::new(Mutex::new(Vec::new()));
    let order = Arc::new(Mutex::new(Vec::new()));
    let sink = ProposalSink(Arc::clone(&order));
    let approved = Arc::clone(&approvals);
    let approved_order = Arc::clone(&order);
    let approve = move |name: &str, target: &str| {
        approved_order.lock().unwrap().push("approved");
        approved
            .lock()
            .unwrap()
            .push((name.to_owned(), target.to_owned()));
        true
    };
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
            Arc::new(Script::default()),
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
    assert_eq!(result.exchanges, 6);
    assert_eq!(result.final_text, "Done");
    assert_eq!(
        fs::read_to_string(workspace.join("note.txt")).unwrap(),
        "new\n"
    );
    assert_eq!(
        approvals.lock().unwrap().as_slice(),
        &[("edit_file".into(), "note.txt".into())]
    );
    assert_eq!(order.lock().unwrap().as_slice(), &["proposed", "approved"]);
    assert_eq!(result.messages.len(), 11);
    assert_eq!(result.messages[1].role, Role::Tool);
    let mut stored = store.messages(&id).unwrap();
    super::fence_history(&mut stored);
    assert_eq!(stored, result.messages);
    let connection = rusqlite::Connection::open(&database).unwrap();
    let checkpoint_id: String = connection
        .query_row("SELECT id FROM checkpoints", [], |row| row.get(0))
        .unwrap();
    let checkpoint = store.load_checkpoint(&checkpoint_id).unwrap().unwrap();
    assert_eq!(checkpoint.files.len(), 1);
    assert_eq!(
        blobs
            .get(checkpoint.files[0].blob_hash.as_deref().unwrap())
            .unwrap(),
        b"old\n"
    );
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "the fixture keeps setup and assertions together"
)]
async fn tool_exchange_limit_allows_sixty_provider_responses() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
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
    let mut store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let id = SessionId::new("fixture");
    let loop_runner = ToolLoop::new(PathGuard::new(&workspace).unwrap());
    let approve = |_: &str, _: &str| true;
    let provider = Arc::new(EndlessListScript::default());
    let mut context = ToolLoopContext {
        session_id: &id,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approve,
        mode: &super::ask_mode,
        sink: None,
    };
    let error = loop_runner
        .run(
            Arc::clone(&provider) as Arc<dyn ChatProvider>,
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
        .unwrap_err();
    drop(context);
    match error {
        CoreError::InvalidInput { message } => {
            assert!(
                message.starts_with("tool exchange limit reached after 60 steps"),
                "unexpected error: {message}"
            );
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(*provider.0.lock().unwrap(), 60);
}

#[test]
fn invalid_arguments_and_denial_do_not_mutate() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("note.txt"), "old").unwrap();
    let loop_runner = ToolLoop::new(PathGuard::new(root.path()).unwrap());
    let prepared = loop_runner
        .registry
        .prepare(
            "write_file",
            r#"{"path":"note.txt","text":"new"}"#,
            &super::PrepareContext {
                guard: &PathGuard::new(root.path()).unwrap(),
            },
        )
        .unwrap();
    assert!(matches!(
        super::permissions::decide(
            tether_types::PermissionMode::Plan,
            prepared.effect,
            &[],
            super::permissions::PermissionRequest {
                tool: "write_file",
                target: "note.txt",
                executor: None
            },
        ),
        super::permissions::Decision::Block { .. }
    ));
    let malformed = loop_runner.registry.prepare(
        "read_file",
        r#"{"path":12}"#,
        &super::PrepareContext {
            guard: &PathGuard::new(root.path()).unwrap(),
        },
    );
    assert!(malformed.unwrap_err().contains("path must be a string"));
    assert_eq!(
        fs::read_to_string(root.path().join("note.txt")).unwrap(),
        "old"
    );
}

/// Caps tool output for the model and tells it how to read the rest.
fn truncate(value: &str) -> String {
    if value.chars().count() <= super::MAX_RESULT_CHARS {
        return value.to_owned();
    }
    let mut output: String = value.chars().take(super::MAX_RESULT_CHARS).collect();
    output.push_str(
        "\n[output truncated; use read_file with start_line and end_line, or grep with a narrower pattern]");
    output
}

#[test]
fn truncated_tool_output_tells_the_model_how_to_read_more() {
    let text = truncate(&"x".repeat(super::MAX_RESULT_CHARS + 1));

    assert!(text.contains("read_file with start_line and end_line"));
    assert!(text.contains("grep with a narrower pattern"));
}
