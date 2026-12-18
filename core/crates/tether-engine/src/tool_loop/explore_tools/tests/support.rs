use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, ResponseUsage, StopReason, StreamEvent,
};
use tether_store::{BlobStore, Store};
use tether_types::{MessagePart, ModelRef, PermissionMode, Provider, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

use crate::budget::BudgetGate;
use crate::tool_loop::explore_tools::{ExploreError, ExploreInput, ExploreLimits, ExploreTools};
use crate::tool_loop::registry::ToolHandler;
use crate::tool_loop::{PrepareContext, ToolLoopContext, ToolOutput, TurnOptions};

pub(super) struct Script {
    nested_step: Mutex<usize>,
    outer_step: Mutex<usize>,
    forbidden: bool,
    delayed: bool,
    nested_failure: bool,
    started: Option<Arc<Notify>>,
}

impl Script {
    pub(super) fn new(forbidden: bool) -> Self {
        Self {
            nested_step: Mutex::new(0),
            outer_step: Mutex::new(0),
            forbidden,
            delayed: false,
            nested_failure: false,
            started: None,
        }
    }

    pub(super) fn failing_nested() -> Self {
        Self {
            nested_failure: true,
            ..Self::new(false)
        }
    }

    pub(super) fn delayed_nested(started: Arc<Notify>) -> Self {
        Self {
            delayed: true,
            started: Some(started),
            ..Self::new(false)
        }
    }
}

impl ChatProvider for Script {
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        let nested = request.system.contains("read-only exploration");
        if nested {
            Box::pin(self.nested_chat(events, cancel))
        } else {
            Box::pin(self.outer_chat(request, events))
        }
    }
}

impl Script {
    fn next(counter: &Mutex<usize>) -> usize {
        let mut current = counter.lock().unwrap();
        let step = *current;
        *current += 1;
        step
    }

    async fn nested_chat(
        &self,
        events: mpsc::Sender<StreamEvent>,
        cancel: CancellationToken,
    ) -> Result<(), ProviderError> {
        let step = Self::next(&self.nested_step);
        if let Some(started) = &self.started {
            started.notify_one();
        }
        if self.nested_failure {
            return Err(ProviderError::Network {
                message: "nested provider failed".into(),
            });
        }
        if self.delayed {
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(2)) => {}
                () = cancel.cancelled() => return Err(ProviderError::Cancelled),
            }
        }
        if self.forbidden {
            self.forbidden_chat(step, &events).await
        } else {
            self.normal_chat(step, &events).await
        }
    }

    async fn forbidden_chat(
        &self,
        step: usize,
        events: &mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        match step {
            0 => {
                call(
                    events,
                    "write_file",
                    r#"{"path":"changed.txt","text":"bad"}"#,
                )
                .await
            }
            1 => call(events, "run", r#"{"command":"touch changed.txt"}"#).await,
            2 => call(events, "git_status", "{}").await,
            3 => call(events, "explore", r#"{"task":"again"}"#).await,
            _ => text(events, "No matching file found.").await,
        }
    }

    async fn normal_chat(
        &self,
        step: usize,
        events: &mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        match step {
            0 => call(events, "grep", r#"{"pattern":"needle"}"#).await,
            1 => call(events, "read_file", r#"{"path":"src/lib.rs"}"#).await,
            _ => {
                text(
                    events,
                    "src/lib.rs:1 contains the requested item. Nothing else was found.",
                )
                .await
            }
        }
    }

    async fn outer_chat(
        &self,
        request: &ChatRequest,
        events: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        if Self::next(&self.outer_step) == 0 {
            call(&events, "explore", r#"{"task":"find the needle"}"#).await
        } else {
            assert!(
                request
                    .messages
                    .iter()
                    .flat_map(|message| message.parts.iter())
                    .any(|part| matches!(part, MessagePart::ToolResult { .. }))
            );
            text(&events, "Done.").await
        }
    }
}

pub(super) fn always_approve(_: &str, _: &str) -> bool {
    true
}

pub(super) fn plan_mode() -> PermissionMode {
    PermissionMode::Plan
}

pub(super) struct FinalProvider;

impl ChatProvider for FinalProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move { text(&events, "The report is empty.").await })
    }
}

pub(super) struct InfiniteProvider {
    pub(super) calls: Mutex<usize>,
}

impl ChatProvider for InfiniteProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        let step = self.next_call();
        Box::pin(async move {
            call(
                &events,
                "grep",
                &format!(r#"{{"pattern":"needle-{step}"}}"#),
            )
            .await
        })
    }
}

impl InfiniteProvider {
    fn next_call(&self) -> usize {
        let mut calls = self.calls.lock().unwrap();
        let step = *calls;
        *calls += 1;
        step
    }
}

pub(super) struct BlockingProvider;

impl ChatProvider for BlockingProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        _events: mpsc::Sender<StreamEvent>,
        cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(2)) => Ok(()),
                () = cancel.cancelled() => Err(ProviderError::Cancelled),
            }
        })
    }
}

pub(super) struct UsageProvider;

impl ChatProvider for UsageProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            events
                .send(StreamEvent::Usage(ResponseUsage {
                    input_tokens: 10,
                    output_tokens: 2,
                    ..ResponseUsage::default()
                }))
                .await
                .map_err(|_| ProviderError::Cancelled)?;
            text(&events, "Usage was recorded.").await
        })
    }
}

pub(super) async fn run_direct(
    fixture: &mut Fixture,
    provider: Arc<dyn ChatProvider>,
    limits: ExploreLimits,
    budget: Option<&BudgetGate>,
    cancel: CancellationToken,
) -> Result<ToolOutput, ExploreError> {
    let guard = PathGuard::new(fixture.root.path()).unwrap();
    let call = ExploreTools::new()
        .prepare(
            "explore",
            r#"{"task":"find the needle"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let options = tether_providers::ChatRequestOptions::default();
    let turn = TurnOptions {
        budget,
        options: &options,
    };
    let mut context = ToolLoopContext {
        session_id: &fixture.session,
        store: &mut fixture.store,
        blobs: &fixture.blobs,
        cancel,
        approver: &always_approve,
        mode: &plan_mode,
        sink: None,
    };
    ExploreTools::new()
        .run(ExploreInput {
            call,
            tool_call_id: &ToolCallId::new("explore-call"),
            guard: &guard,
            provider,
            context: &mut context,
            turn,
            limits,
        })
        .await
}

async fn call(
    events: &mpsc::Sender<StreamEvent>,
    name: &str,
    args: &str,
) -> Result<(), ProviderError> {
    let id = ToolCallId::new(format!("call-{name}"));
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
            json_fragment: args.into(),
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

async fn text(events: &mpsc::Sender<StreamEvent>, value: &str) -> Result<(), ProviderError> {
    events
        .send(StreamEvent::TextDelta { text: value.into() })
        .await
        .map_err(|_| ProviderError::Cancelled)?;
    events
        .send(StreamEvent::Finished {
            stop_reason: StopReason::EndTurn,
        })
        .await
        .map_err(|_| ProviderError::Cancelled)
}

pub(super) struct Fixture {
    pub(super) root: tempfile::TempDir,
    pub(super) store: Store,
    pub(super) blobs: BlobStore,
    pub(super) session: SessionId,
}

pub(super) fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/lib.rs"), "needle\n").unwrap();
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("demo", 1).unwrap();
    let session = store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "explore-model".into(),
            },
            PermissionMode::Plan,
            1,
        )
        .unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    Fixture {
        root,
        store,
        blobs,
        session: session.id,
    }
}

pub(super) fn context(fixture: &mut Fixture, cancel: CancellationToken) -> ToolLoopContext<'_> {
    ToolLoopContext {
        session_id: &fixture.session,
        store: &mut fixture.store,
        blobs: &fixture.blobs,
        cancel,
        approver: &always_approve,
        mode: &plan_mode,
        sink: None,
    }
}
