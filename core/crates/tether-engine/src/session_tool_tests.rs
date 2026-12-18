use std::fs;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::{BlobStore, Store};
use tether_types::{
    CoreEvent, MessagePart, ModelRef, PermissionMode, ProjectId, Provider, Role, ToolCallId,
};
use tether_workspace::PathGuard;
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

use crate::session_tests::seeded_store;
use crate::{EventSink, ProviderFactory, SessionActor, ToolRuntime};

struct ReadThenFinish(AtomicUsize);

impl ChatProvider for ReadThenFinish {
    #[expect(
        clippy::excessive_nesting,
        reason = "the scripted provider sends two distinct responses"
    )]
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let step = self.0.fetch_add(1, Ordering::SeqCst);
            assert_eq!(request.tools.len(), 10);
            if step == 0 {
                let id = ToolCallId::new("read-1");
                events
                    .send(StreamEvent::ToolCallStarted {
                        id: id.clone(),
                        name: "read_file".into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::ToolCallArgsDelta {
                        id: id.clone(),
                        json_fragment: r#"{"path":"note.txt"}"#.into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::ToolCallFinished { id })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::Finished {
                        stop_reason: StopReason::ToolUse,
                    })
                    .await
                    .unwrap();
            } else {
                assert_eq!(step, 1);
                assert_eq!(request.messages.len(), 3);
                events
                    .send(StreamEvent::TextDelta {
                        text: "Done".into(),
                    })
                    .await
                    .unwrap();
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                events
                    .send(StreamEvent::Finished {
                        stop_reason: StopReason::EndTurn,
                    })
                    .await
                    .unwrap();
            }
            Ok(())
        })
    }
}

struct BlockingProvider {
    started: Arc<Notify>,
    gate: Arc<Notify>,
}

impl ChatProvider for BlockingProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            self.started.notify_one();
            self.gate.notified().await;
            events
                .send(StreamEvent::Finished {
                    stop_reason: StopReason::EndTurn,
                })
                .await
                .map_err(|_| ProviderError::Cancelled)
        })
    }
}

struct Recorder(mpsc::UnboundedSender<CoreEvent>);

impl EventSink for Recorder {
    fn on_event(&self, event: CoreEvent) {
        self.0.send(event).unwrap();
    }
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    clippy::excessive_nesting,
    reason = "the actor fixture sets up storage and checks the complete exchange"
)]
async fn session_actor_runs_read_tool_and_reopens_saved_exchange() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    fs::write(workspace.join("note.txt"), "hello").unwrap();
    let database = root.path().join("store.db");
    drop(Store::open(&database).unwrap());
    rusqlite::Connection::open(&database).unwrap().execute(
        "INSERT INTO projects (id, name, path, created_at) VALUES ('project', 'fixture', 'fixture', 1)",
        [],
    ).unwrap();
    let mut store = Store::open(&database).unwrap();
    let session = store
        .create_session(
            &ProjectId::new("project"),
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "fixture".into(),
            },
            PermissionMode::Ask,
            1,
        )
        .unwrap();
    let id = session.id;
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::new(std::sync::Mutex::new(tether_types::PermissionMode::Ask)),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.send_message("Read the note".into()).await.unwrap();
    let mut saw_saved_delta = false;
    loop {
        let event = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
            .await
            .unwrap()
            .unwrap();
        if let CoreEvent::TextDelta {
            message_id, text, ..
        } = &event
        {
            let saved = Store::open(&database).unwrap().messages(&id).unwrap();
            assert!(saved.iter().any(|message| {
                message.id == *message_id
                    && message.parts.iter().any(|part| matches!(part, MessagePart::Text { text: body } if body.contains(text)))
            }));
            saw_saved_delta = true;
        }
        if matches!(event, CoreEvent::TurnFinished { .. }) {
            break;
        }
    }
    drop(handle);
    task.await.unwrap();
    assert!(saw_saved_delta);
    let messages = Store::open(&database).unwrap().messages(&id).unwrap();
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[1].role, Role::Assistant);
    assert!(
        matches!(&messages[2].parts[0], MessagePart::ToolResult { text, .. } if text.contains("hello"))
    );
    assert_eq!(
        messages[3].parts,
        vec![MessagePart::Text {
            text: "Done".into()
        }]
    );
}

#[tokio::test]
async fn bypass_active_follows_enable_and_disable_for_tool_sessions() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::new(std::sync::Mutex::new(PermissionMode::Ask)),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    assert!(!handle.bypass_active().await.unwrap());
    handle.enable_bypass().await.unwrap();
    assert!(handle.bypass_active().await.unwrap());
    handle.disable_bypass().await.unwrap();
    assert!(!handle.bypass_active().await.unwrap());
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn bypass_resets_to_the_saved_mode_when_the_actor_ends() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let mode = Arc::new(std::sync::Mutex::new(PermissionMode::Ask));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::clone(&mode),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.enable_bypass().await.unwrap();
    assert_eq!(*mode.lock().unwrap(), PermissionMode::Bypass);
    drop(handle);
    task.await.unwrap();
    assert_eq!(*mode.lock().unwrap(), PermissionMode::Ask);
}

#[tokio::test]
async fn running_a_plan_switches_to_the_selected_mode_before_the_turn() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let mode = Arc::new(std::sync::Mutex::new(PermissionMode::Plan));
    let store = {
        let store = store;
        store
            .set_session_mode(&id, PermissionMode::Plan, 2)
            .unwrap();
        store
    };
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::clone(&mode),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.run_plan(PermissionMode::Ask).await.unwrap();
    while !matches!(
        crate::session_tests::next_event(&mut rx).await,
        CoreEvent::TurnFinished { .. }
    ) {}
    assert_eq!(*mode.lock().unwrap(), PermissionMode::Ask);
    assert_eq!(
        Store::open(&root.path().join("store.db"))
            .unwrap()
            .load_session(&id)
            .unwrap()
            .unwrap()
            .mode,
        PermissionMode::Ask
    );
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn ending_bypass_returns_to_the_mode_a_plan_selected() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    store
        .set_session_mode(&id, PermissionMode::Plan, 2)
        .unwrap();
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let mode = Arc::new(std::sync::Mutex::new(PermissionMode::Plan));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::clone(&mode),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.run_plan(PermissionMode::Ask).await.unwrap();
    while !matches!(
        crate::session_tests::next_event(&mut rx).await,
        CoreEvent::TurnFinished { .. }
    ) {}

    handle.enable_bypass().await.unwrap();
    handle.disable_bypass().await.unwrap();

    assert_eq!(*mode.lock().unwrap(), PermissionMode::Ask);
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn bypass_active_is_false_for_a_plain_session() {
    let root = tempfile::tempdir().unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let provider: Arc<dyn ChatProvider> = Arc::new(ReadThenFinish(AtomicUsize::new(0)));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (actor, handle) =
        crate::SessionActor::new(store, &id, provider, Arc::new(Recorder(tx))).unwrap();
    let task = tokio::spawn(actor.run());
    assert!(
        !tokio::time::timeout(Duration::from_millis(200), handle.bypass_active())
            .await
            .unwrap()
            .unwrap()
    );
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn bypass_active_does_not_wait_for_a_running_turn() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let started = Arc::new(Notify::new());
    let gate = Arc::new(Notify::new());
    let provider: Arc<dyn ChatProvider> = Arc::new(BlockingProvider {
        started: Arc::clone(&started),
        gate: Arc::clone(&gate),
    });
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let mode = Arc::new(std::sync::Mutex::new(PermissionMode::Ask));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode: Arc::clone(&mode),
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.send_message("Hi".into()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), started.notified())
        .await
        .unwrap();
    assert!(
        !tokio::time::timeout(Duration::from_millis(200), handle.bypass_active())
            .await
            .unwrap()
            .unwrap()
    );
    *mode.lock().unwrap() = PermissionMode::Bypass;
    assert!(
        tokio::time::timeout(Duration::from_millis(200), handle.bypass_active())
            .await
            .unwrap()
            .unwrap()
    );
    gate.notify_one();
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn context_usage_does_not_wait_for_a_running_turn() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    let (store, id) = seeded_store(&root.path().join("store.db"));
    let started = Arc::new(Notify::new());
    let gate = Arc::new(Notify::new());
    let provider: Arc<dyn ChatProvider> = Arc::new(BlockingProvider {
        started: Arc::clone(&started),
        gate: Arc::clone(&gate),
    });
    let factory: ProviderFactory = Arc::new(move || Ok(Arc::clone(&provider)));
    let mode = Arc::new(std::sync::Mutex::new(PermissionMode::Ask));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new_with_tool_runtime(
        store,
        &id,
        factory,
        Arc::new(Recorder(tx)),
        ToolRuntime {
            guard: PathGuard::new(&workspace).unwrap(),
            blobs: BlobStore::open(root.path().join("blobs")).unwrap(),
            approver: Arc::new(|_: &str, _: &str| false),
            mode,
            handlers: Vec::new(),
            linter: None,
        },
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    handle.send_message("Hi".into()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), started.notified())
        .await
        .unwrap();
    let usage = tokio::time::timeout(Duration::from_millis(200), handle.context_usage())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(usage.context_tokens, 0);
    gate.notify_one();
    drop(handle);
    task.await.unwrap();
}
