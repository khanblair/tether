#![expect(
    clippy::excessive_nesting,
    reason = "the scripted provider keeps tool response ordering visible"
)]

use std::fs;
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_skills::{DiscoverInput, SkillsCatalog};
use tether_store::Store;
use tether_types::{ModelRef, PermissionMode, Provider, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::KnowledgeTools;
use crate::{ToolLoop, ToolLoopContext};

#[derive(Default)]
struct MemoryProvider(AtomicUsize);

impl ChatProvider for MemoryProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                let id = ToolCallId::new("memory-call");
                events
                    .send(StreamEvent::ToolCallStarted {
                        id: id.clone(),
                        name: "memory".into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::ToolCallArgsDelta {
                        id: id.clone(),
                        json_fragment:
                            r#"{"target":"memory","action":"add","entry":"durable fact"}"#.into(),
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
                events
                    .send(StreamEvent::TextDelta {
                        text: "done".into(),
                    })
                    .await
                    .unwrap();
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

fn knowledge_tools(database: &Path, root: &Path) -> KnowledgeTools {
    let user_dir = root.join("skills");
    fs::create_dir_all(&user_dir).unwrap();
    let source_dir = user_dir.clone();
    let source: super::SkillCatalogSource = Arc::new(move || {
        Ok(SkillsCatalog::discover(DiscoverInput {
            project_root: None,
            project_trusted: false,
            user_dir: &source_dir,
            bundled: &[],
        }))
    });
    KnowledgeTools::new(
        source,
        user_dir,
        root.join("memory"),
        root.join("vault"),
        Arc::new(Mutex::new(Store::open(database).unwrap())),
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the integration helper owns the complete approval and write fixture"
)]
async fn run_memory_write(
    mode: PermissionMode,
    approval_enabled: bool,
) -> (tempfile::TempDir, Vec<String>) {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    store
        .set_write_approval("memory_write_approval", approval_enabled)
        .unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let stored_mode = if mode == PermissionMode::Bypass {
        PermissionMode::Ask
    } else {
        mode
    };
    let session = store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "test-model".into(),
            },
            stored_mode,
            1,
        )
        .unwrap();
    let tools = knowledge_tools(&database, directory.path());
    let guard = PathGuard::new(directory.path()).unwrap();
    let blobs = tether_store::BlobStore::open(directory.path().join("blobs")).unwrap();
    let loop_runner = ToolLoop::with_handlers(guard, vec![Arc::new(tools)]).unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);
    let approver = move |tool: &str, target: &str| {
        recorded.lock().unwrap().push(format!("{tool}: {target}"));
        false
    };
    let mode_source = || mode;
    let mut context = ToolLoopContext {
        session_id: &session.id,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approver,
        mode: &mode_source,
        sink: None,
    };
    loop_runner
        .run(
            Arc::new(MemoryProvider::default()),
            ChatRequest {
                model_id: "test-model".into(),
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
    (directory, requests.lock().unwrap().clone())
}

#[tokio::test]
async fn ask_mode_memory_write_waits_for_approval_and_denial_writes_nothing() {
    let (directory, requests) = run_memory_write(PermissionMode::Ask, false).await;
    assert_eq!(requests.len(), 1);
    assert!(requests[0].contains("memory/MEMORY.md"), "{requests:?}");
    assert!(
        requests[0].contains("Preview: durable fact"),
        "{requests:?}"
    );
    assert!(!directory.path().join("memory/MEMORY.md").exists());
}

#[tokio::test]
async fn auto_mode_memory_write_goes_through_without_approval() {
    let (directory, requests) = run_memory_write(PermissionMode::Auto, false).await;
    assert_eq!(requests, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(directory.path().join("memory/MEMORY.md")).unwrap(),
        "durable fact"
    );
}

#[tokio::test]
async fn enabled_memory_write_reaches_approver_in_auto_and_accept_edits() {
    for mode in [PermissionMode::Auto, PermissionMode::AcceptEdits] {
        let (directory, requests) = run_memory_write(mode, true).await;
        assert_eq!(requests.len(), 1, "{mode:?}");
        assert!(requests[0].contains("memory/MEMORY.md"), "{requests:?}");
        assert!(!directory.path().join("memory/MEMORY.md").exists());
    }
}

#[tokio::test]
async fn bypass_memory_write_runs_with_or_without_the_switch() {
    for approval_enabled in [false, true] {
        let (directory, requests) =
            run_memory_write(PermissionMode::Bypass, approval_enabled).await;
        assert!(requests.is_empty(), "{approval_enabled}: {requests:?}");
        assert_eq!(
            fs::read_to_string(directory.path().join("memory/MEMORY.md")).unwrap(),
            "durable fact"
        );
    }
}
