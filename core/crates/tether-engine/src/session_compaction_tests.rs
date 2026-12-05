#![expect(
    clippy::excessive_nesting,
    reason = "test scripts and event loops keep their expected order visible"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, ResponseUsage, StopReason, StreamEvent,
};
use tether_store::Store;
use tether_types::{
    CoreEvent, MessagePart, ModelCaps, ModelInfo, Provider, Role, SessionId, ToolCallId,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::SessionActor;
use crate::session::SessionHandle;
use crate::session_tests::{Recorder, next_event, seeded_store};
use crate::session_usage_tests::{exhaust_daily_budget, five_turns};

struct CompactionContextProvider(Arc<AtomicUsize>);

struct CompactionContinuationProvider {
    requests: Arc<Mutex<Vec<ChatRequest>>>,
    fail_summary: bool,
}

type CompactionSession = (
    SessionId,
    SessionHandle,
    mpsc::UnboundedReceiver<CoreEvent>,
    tokio::task::JoinHandle<()>,
    Arc<Mutex<Vec<ChatRequest>>>,
);

impl ChatProvider for CompactionContextProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let call = self.0.fetch_add(1, Ordering::SeqCst);
            events
                .send(StreamEvent::TextDelta {
                    text: "final".into(),
                })
                .await
                .unwrap();
            events
                .send(StreamEvent::Usage(ResponseUsage {
                    input_tokens: if call >= 5 { 10 } else { 100 },
                    output_tokens: 1,
                    ..ResponseUsage::default()
                }))
                .await
                .unwrap();
            events
                .send(StreamEvent::Finished {
                    stop_reason: StopReason::EndTurn,
                })
                .await
                .unwrap();
            Ok(())
        })
    }
}

impl ChatProvider for CompactionContinuationProvider {
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            self.requests.lock().unwrap().push(request.clone());
            let summary = request
                .system
                .starts_with("Write a faithful working summary");
            if summary && self.fail_summary {
                return Err(ProviderError::Network {
                    message: "summary provider failed".into(),
                });
            }
            let text = if summary {
                "Summary names the original migration task. Original task: migrate the billing records without losing the audit trail."
            } else {
                "final answer"
            };
            events
                .send(StreamEvent::TextDelta { text: text.into() })
                .await
                .unwrap();
            events
                .send(StreamEvent::Finished {
                    stop_reason: StopReason::EndTurn,
                })
                .await
                .unwrap();
            Ok(())
        })
    }
}

#[tokio::test]
async fn a_compaction_summary_counts_toward_session_usage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (handle, mut rx, id, task) = five_turns(&path, &calls).await;
    let before = Store::open(&path).unwrap().session_usage(&id).unwrap();
    assert_eq!((before.tokens_in, before.tokens_out), (500, 250));

    handle
        .compact(Some("release blockers".into()))
        .await
        .unwrap();
    let mut updated = None;
    while let Ok(Some(event)) =
        tokio::time::timeout(std::time::Duration::from_millis(200), rx.recv()).await
    {
        if let CoreEvent::UsageUpdated { usage, .. } = event {
            updated = Some(usage);
        }
    }
    drop(handle);
    task.await.unwrap();
    let after = Store::open(&path).unwrap().session_usage(&id).unwrap();
    assert_eq!((after.tokens_in, after.tokens_out), (600, 300));
    assert_eq!(updated.map(|usage| usage.tokens_in), Some(600));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 6);
    assert_eq!(
        Store::open(&path).unwrap().compactions(&id).unwrap()[0].focus,
        Some("release blockers".into())
    );
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one test traces compaction, continuation, usage, and the retained tail"
)]
async fn automatic_compaction_keeps_the_task_in_the_same_turn() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (mut store, id) = seeded_store(&path);
    store
        .replace_models(
            Provider::Anthropic,
            &[ModelInfo {
                provider: Provider::Anthropic,
                id: "test-model".into(),
                display_name: "Test".into(),
                context_window: Some(1),
                max_output_tokens: None,
                price: None,
                caps: ModelCaps::UNKNOWN,
            }],
            1,
        )
        .unwrap();
    store.set_compaction_threshold(50).unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new(
        store,
        &id,
        Arc::new(CompactionContextProvider(Arc::clone(&calls))),
        Arc::new(Recorder(tx)),
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    for turn in 0..4 {
        handle.send_message(format!("turn {turn}")).await.unwrap();
        while !matches!(next_event(&mut rx).await, CoreEvent::TurnFinished { .. }) {}
    }
    assert_eq!(handle.context_usage().await.unwrap().context_tokens, 100);
    handle
        .send_message("continue the same task".into())
        .await
        .unwrap();
    let mut compacted = false;
    let mut seen = Vec::new();
    loop {
        let event = next_event(&mut rx).await;
        seen.push(format!("{event:?}"));
        match event {
            CoreEvent::ContextCompacted { .. } => compacted = true,
            CoreEvent::TurnFinished { .. } => break,
            _ => {}
        }
    }
    assert!(compacted, "events: {seen:?}");
    assert_eq!(handle.context_usage().await.unwrap().context_tokens, 10);
    assert_eq!(calls.load(Ordering::SeqCst), 6);
    let messages = Store::open(&path).unwrap().context_messages(&id).unwrap();
    assert!(messages.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::CompactionSummary { .. }))
    }));
    assert!(messages.iter().any(|message| {
        message.parts.iter().any(
            |part| matches!(part, MessagePart::Text { text } if text == "continue the same task"),
        )
    }));
    assert!(messages.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::Text { text } if text == "final"))
    }));
    drop(handle);
    task.await.unwrap();
}

fn seed_compaction_history(store: &mut Store, id: &SessionId) {
    seed_compaction_model(store);
    store.set_compaction_threshold(50).unwrap();
    store
        .begin_turn(
            id,
            "Original task: migrate the billing records without losing the audit trail.",
            2,
        )
        .unwrap();
    append_middle_tool_exchange(store, id);
    append_assistant_text(
        store,
        id,
        "Old exchange finished after checking the audit trail.",
        5,
    );
    append_recent_exchange(store, id, "earlier exchange", "earlier reply");
    for (user, answer) in [
        ("first recent exchange", "first recent reply"),
        ("second recent exchange", "second recent reply"),
    ] {
        append_recent_exchange(store, id, user, answer);
    }
}

fn seed_compaction_model(store: &mut Store) {
    store
        .replace_models(
            Provider::Anthropic,
            &[ModelInfo {
                provider: Provider::Anthropic,
                id: "test-model".into(),
                display_name: "Test".into(),
                context_window: Some(1_000),
                max_output_tokens: None,
                price: None,
                caps: ModelCaps::UNKNOWN,
            }],
            1,
        )
        .unwrap();
}

fn append_middle_tool_exchange(store: &mut Store, id: &SessionId) {
    store
        .append_message(
            id,
            Role::Assistant,
            &[MessagePart::ToolCall {
                id: ToolCallId::new("middle-call"),
                tool: "read_file".into(),
                args_json: r#"{"path":"audit.md"}"#.into(),
            }],
            3,
        )
        .unwrap();
    store
        .append_message(
            id,
            Role::Tool,
            &[MessagePart::ToolResult {
                tool_call_id: ToolCallId::new("middle-call"),
                is_error: false,
                text: "middle tool result with audit details and migration notes".into(),
                result_ref: None,
            }],
            4,
        )
        .unwrap();
}

fn append_assistant_text(store: &mut Store, id: &SessionId, text: &str, seq: i64) {
    store
        .append_message(
            id,
            Role::Assistant,
            &[MessagePart::Text { text: text.into() }],
            seq,
        )
        .unwrap();
}

fn append_recent_exchange(store: &mut Store, id: &SessionId, user: &str, answer: &str) {
    store.begin_turn(id, user, 6).unwrap();
    append_assistant_text(store, id, answer, 7);
}

fn request_text(request: &ChatRequest) -> String {
    context_text(&request.messages)
}

fn context_text(messages: &[tether_types::Message]) -> String {
    messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::Text { text } | MessagePart::CompactionSummary { text } => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn has_orphan_tool_result(messages: &[tether_types::Message]) -> bool {
    let calls = messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::ToolCall { id, .. } => Some(id),
            _ => None,
        })
        .collect::<Vec<_>>();
    messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::ToolResult { tool_call_id, .. } => Some(tool_call_id),
            _ => None,
        })
        .any(|id| !calls.contains(&id))
}

fn assert_compaction_before_finish(events: &[CoreEvent]) {
    let summary_index = events
        .iter()
        .position(|event| matches!(event, CoreEvent::ContextCompacted { .. }))
        .unwrap();
    let finished_index = events
        .iter()
        .position(|event| matches!(event, CoreEvent::TurnFinished { .. }))
        .unwrap();
    assert!(summary_index < finished_index);
}

fn assert_continuation_context(text: &str) {
    for expected in [
        "Summary names the original migration task",
        "Original task: migrate the billing records",
        "first recent exchange",
        "first recent reply",
        "second recent exchange",
        "second recent reply",
        "new message after compaction",
    ] {
        assert!(
            text.contains(expected),
            "request text missing {expected:?}: {text}"
        );
    }
}

fn assert_no_tool_results(messages: &[tether_types::Message]) {
    assert!(!has_orphan_tool_result(messages));
    assert!(!messages.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::ToolResult { .. }))
    }));
}

async fn send_and_wait_for_finish(
    handle: &SessionHandle,
    rx: &mut mpsc::UnboundedReceiver<CoreEvent>,
    text: &str,
) {
    handle.send_message(text.into()).await.unwrap();
    while !matches!(next_event(rx).await, CoreEvent::TurnFinished { .. }) {}
}

async fn collect_turn_events(
    handle: &SessionHandle,
    rx: &mut mpsc::UnboundedReceiver<CoreEvent>,
    text: &str,
) -> Vec<CoreEvent> {
    handle.send_message(text.into()).await.unwrap();
    let mut events = Vec::new();
    loop {
        let event = next_event(rx).await;
        let finished = matches!(event, CoreEvent::TurnFinished { .. });
        events.push(event);
        if finished {
            return events;
        }
    }
}

fn start_compaction_session(path: &std::path::Path, fail_summary: bool) -> CompactionSession {
    let (mut store, id) = seeded_store(path);
    seed_compaction_history(&mut store, &id);
    let request_log = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new(
        store,
        &id,
        Arc::new(CompactionContinuationProvider {
            requests: Arc::clone(&request_log),
            fail_summary,
        }),
        Arc::new(Recorder(tx)),
    )
    .unwrap();
    (id, handle, rx, tokio::spawn(actor.run()), request_log)
}

#[tokio::test]
async fn automatic_compaction_continues_with_the_summary_and_recent_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (id, handle, mut rx, task, request_log) = start_compaction_session(&path, false);
    let events = collect_turn_events(&handle, &mut rx, "new message after compaction").await;

    assert!(matches!(
        events
            .iter()
            .find(|event| matches!(event, CoreEvent::ContextCompacted { .. })),
        Some(CoreEvent::ContextCompacted { .. })
    ));
    assert_compaction_before_finish(&events);
    let (summary_count, final_text, final_messages, request_count) = {
        let requests = request_log.lock().unwrap();
        let final_request = requests.last().unwrap();
        (
            requests
                .iter()
                .filter(|request| {
                    request
                        .system
                        .starts_with("Write a faithful working summary")
                })
                .count(),
            request_text(final_request),
            final_request.messages.clone(),
            requests.len(),
        )
    };
    assert_eq!(summary_count, 1);
    assert_continuation_context(&final_text);
    assert_no_tool_results(&final_messages);

    let saved = Store::open(&path).unwrap().messages(&id).unwrap();
    assert!(saved.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::Text { text } if text == "final answer"))
    }));
    send_and_wait_for_finish(&handle, &mut rx, "second turn after compaction").await;
    assert_eq!(
        Store::open(&path).unwrap().compactions(&id).unwrap().len(),
        1
    );
    assert_eq!(request_count + 1, 3);
    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn compaction_failure_reports_error_without_adding_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (mut store, id) = seeded_store(&path);
    seed_compaction_history(&mut store, &id);
    let before = store.messages(&id).unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new(
        store,
        &id,
        Arc::new(CompactionContinuationProvider {
            requests: Arc::new(Mutex::new(Vec::new())),
            fail_summary: true,
        }),
        Arc::new(Recorder(tx)),
    )
    .unwrap();
    let task = tokio::spawn(actor.run());

    handle
        .send_message("new message that must be retained".into())
        .await
        .unwrap();
    let error = loop {
        if let CoreEvent::TurnFailed { error, .. } = next_event(&mut rx).await {
            break error;
        }
    };
    assert_eq!(
        error,
        tether_types::CoreError::Network {
            message: "network error: summary provider failed".into()
        }
    );
    let saved = Store::open(&path).unwrap();
    assert_eq!(
        saved.load_session(&id).unwrap().unwrap().status,
        tether_types::SessionStatus::Failed
    );
    let after = saved.messages(&id).unwrap();
    assert_eq!(&after[..before.len()], before.as_slice());
    assert!(matches!(
        after.last().and_then(|message| message.parts.first()),
        Some(MessagePart::Text { text }) if text == "new message that must be retained"
    ));
    assert_eq!(saved.compactions(&id).unwrap().len(), 0);
    drop(handle);
    task.await.unwrap();
}

async fn manual_compaction_context() -> Vec<tether_types::Message> {
    let manual_dir = tempfile::tempdir().unwrap();
    let manual_path = manual_dir.path().join("sessions.db");
    let (mut manual_store, manual_id) = seeded_store(&manual_path);
    seed_compaction_history(&mut manual_store, &manual_id);
    let (manual_tx, _manual_rx) = mpsc::unbounded_channel();
    let (manual_actor, manual_handle) = SessionActor::new(
        manual_store,
        &manual_id,
        Arc::new(CompactionContinuationProvider {
            requests: Arc::new(Mutex::new(Vec::new())),
            fail_summary: false,
        }),
        Arc::new(Recorder(manual_tx)),
    )
    .unwrap();
    let manual_task = tokio::spawn(manual_actor.run());
    manual_handle.compact(None).await.unwrap();
    let manual_context = Store::open(&manual_path)
        .unwrap()
        .context_messages(&manual_id)
        .unwrap();
    assert_no_tool_results(&manual_context);
    assert!(manual_context.iter().any(|message| {
        message
            .parts
            .iter()
            .any(|part| matches!(part, MessagePart::CompactionSummary { .. }))
    }));

    drop(manual_handle);
    manual_task.await.unwrap();
    manual_context
}

async fn automatic_compaction_context() -> Vec<tether_types::Message> {
    let auto_dir = tempfile::tempdir().unwrap();
    let auto_path = auto_dir.path().join("sessions.db");
    let (mut auto_store, auto_id) = seeded_store(&auto_path);
    seed_compaction_history(&mut auto_store, &auto_id);
    let (auto_tx, mut auto_rx) = mpsc::unbounded_channel();
    let (auto_actor, auto_handle) = SessionActor::new(
        auto_store,
        &auto_id,
        Arc::new(CompactionContinuationProvider {
            requests: Arc::new(Mutex::new(Vec::new())),
            fail_summary: false,
        }),
        Arc::new(Recorder(auto_tx)),
    )
    .unwrap();
    let auto_task = tokio::spawn(auto_actor.run());
    send_and_wait_for_finish(&auto_handle, &mut auto_rx, "new message").await;
    let auto_context = Store::open(&auto_path)
        .unwrap()
        .context_messages(&auto_id)
        .unwrap();
    drop(auto_handle);
    auto_task.await.unwrap();
    auto_context
}

#[tokio::test]
async fn manual_compaction_has_the_same_replaced_range_shape_as_auto_compaction() {
    let manual_context = manual_compaction_context().await;
    let auto_context = automatic_compaction_context().await;
    assert_no_tool_results(&auto_context);
    assert!(auto_context.len() > manual_context.len());
    assert_eq!(
        context_text(&auto_context[..manual_context.len()]),
        context_text(&manual_context)
    );
}

#[tokio::test]
async fn compaction_waits_at_an_exhausted_budget_before_calling_the_provider() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (handle, mut rx, id, task) = five_turns(&path, &calls).await;
    exhaust_daily_budget(&path, &id);
    let compacting = {
        let handle = handle.clone();
        tokio::spawn(async move { handle.compact(None).await })
    };
    loop {
        if matches!(next_event(&mut rx).await, CoreEvent::BudgetReached { .. }) {
            break;
        }
    }
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 5);
    handle.continue_past_budget();
    compacting.await.unwrap().unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 6);
    drop(handle);
    task.await.unwrap();
}
