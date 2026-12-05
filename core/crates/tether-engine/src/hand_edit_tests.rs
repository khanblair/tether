use std::path::Path;
use std::sync::Arc;

use tether_memory::{MemoryAction, MemoryStore, MemoryTarget};
use tether_providers::{BoxFuture, ChatProvider, ChatRequest, ProviderError, StreamEvent};
use tether_store::Store;
use tether_types::{CoreEvent, ModelRef, PermissionMode, ProjectId, Provider, SessionId};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::prompt::PromptSources;
use crate::{EventSink, SessionActor, SessionActorError};

struct NoopProvider;

impl ChatProvider for NoopProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        _events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async { Err(ProviderError::Cancelled) })
    }
}

struct NoopSink;

impl EventSink for NoopSink {
    fn on_event(&self, _event: CoreEvent) {}
}

fn prompt_sources(memory: &Path, vault: &Path) -> PromptSources {
    PromptSources {
        project_name: "Demo".into(),
        memory_root: Some(memory.to_owned()),
        vault_root: Some(vault.to_owned()),
        today: Some("2026-12-05".into()),
        ..PromptSources::default()
    }
}

fn create_session(store: &mut Store, project_id: &ProjectId, now_ms: i64) -> SessionId {
    store
        .create_session(
            project_id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "test-model".into(),
            },
            PermissionMode::Ask,
            now_ms,
        )
        .unwrap()
        .id
}

fn capture_session_snapshot(
    database: &Path,
    session_id: &SessionId,
    sources: PromptSources,
) -> Result<(), SessionActorError> {
    let (actor, _handle) = SessionActor::new_with_provider_factory_and_sources(
        Store::open(database).unwrap(),
        session_id,
        Arc::new(|| Ok(Arc::new(NoopProvider) as Arc<dyn ChatProvider>)),
        Arc::new(NoopSink),
        sources,
    )?;
    drop(actor);
    Ok(())
}

#[test]
fn a_new_session_reads_hand_edits_and_reports_invalid_memory() {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("tether.db");
    let memory = root.path().join("memory");
    let vault = root.path().join("vault");
    let sources = prompt_sources(&memory, &vault);
    let mut store = Store::open(&database).unwrap();
    let project = store.create_project("Demo", 1).unwrap();
    let first_id = create_session(&mut store, &project.id, 1);
    MemoryStore::new(&memory)
        .apply(
            MemoryTarget::Memory,
            MemoryAction::Add("Original line".into()),
        )
        .unwrap();
    drop(store);
    capture_session_snapshot(&database, &first_id, sources.clone()).unwrap();

    std::fs::write(
        memory.join("MEMORY.md"),
        "Changed line\n§\nAppended hand edit",
    )
    .unwrap();
    let mut store = Store::open(&database).unwrap();
    let second_id = create_session(&mut store, &project.id, 2);
    drop(store);
    capture_session_snapshot(&database, &second_id, sources.clone()).unwrap();

    let store = Store::open(&database).unwrap();
    let first = store.load_prompt_snapshot(&first_id).unwrap().unwrap();
    let second = store.load_prompt_snapshot(&second_id).unwrap().unwrap();
    assert!(first.memory_block.contains("Original line"));
    assert!(!first.memory_block.contains("Appended hand edit"));
    assert!(second.memory_block.contains("Changed line"));
    assert!(second.memory_block.contains("Appended hand edit"));

    std::fs::write(memory.join("MEMORY.md"), [0xff, 0xfe]).unwrap();
    let mut store = Store::open(&database).unwrap();
    let third_id = create_session(&mut store, &project.id, 3);
    drop(store);
    assert!(matches!(
        capture_session_snapshot(&database, &third_id, sources),
        Err(SessionActorError::Prompt)
    ));
}
