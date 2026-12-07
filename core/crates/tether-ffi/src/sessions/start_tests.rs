use super::chat_tests::runtime_in;
use super::{ProviderView, SessionRuntimeError};
use crate::sessions::now_ms;
use tether_store::Store;
use tether_types::{MessagePart, PermissionMode, Role, SessionId};

fn project(db: &std::path::Path, name: &str) -> tether_store::ProjectRecord {
    Store::open(db).unwrap().create_project(name, 1).unwrap()
}

fn add_message(db: &std::path::Path, session_id: &str) {
    Store::open(db)
        .unwrap()
        .append_message(
            &SessionId::new(session_id),
            Role::User,
            &[MessagePart::Text {
                text: "hello".into(),
            }],
            2,
        )
        .unwrap();
}

#[test]
fn start_session_reuses_one_empty_session_per_project() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let first_project = project(&db, "First");
    let second_project = project(&db, "Second");

    let first = runtime
        .start_session(first_project.id.as_str(), ProviderView::Anthropic, "first")
        .unwrap();
    let reused = runtime
        .start_session(first_project.id.as_str(), ProviderView::Gemini, "second")
        .unwrap();
    assert_eq!(reused.id, first.id);
    assert_eq!(reused.provider, ProviderView::Gemini);
    assert_eq!(reused.model_id, "second");
    assert_eq!(reused.mode, crate::PermissionModeView::Ask);
    assert_eq!(
        runtime
            .list_sessions(first_project.id.as_str().into())
            .unwrap()
            .len(),
        1
    );

    let other = runtime
        .start_session(second_project.id.as_str(), ProviderView::Anthropic, "other")
        .unwrap();
    assert_ne!(other.id, first.id);
    add_message(&db, &first.id);
    let after_message = runtime
        .start_session(first_project.id.as_str(), ProviderView::Anthropic, "third")
        .unwrap();
    assert_ne!(after_message.id, first.id);
    assert_eq!(
        runtime
            .list_sessions(first_project.id.as_str().into())
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn start_session_does_not_reuse_an_open_runner() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = project(&db, "Runner");
    let first = runtime
        .start_session(project.id.as_str(), ProviderView::Anthropic, "saved")
        .unwrap();
    runtime
        .vault()
        .put("provider-anthropic", "test-key")
        .unwrap();
    let runner = runtime.open_session(&first.id).unwrap();

    let second = runtime
        .start_session(project.id.as_str(), ProviderView::Anthropic, "saved")
        .unwrap();
    assert_ne!(second.id, first.id);
    assert!(
        runtime
            .runners
            .lock()
            .unwrap()
            .contains_key(&SessionId::new(first.id))
    );
    drop(runner);
}

#[test]
fn start_session_skips_a_runner_in_another_runtime_until_it_closes() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime_a, db) = runtime_in(dir.path());
    let project = project(&db, "Other runtime");
    let runtime_b = super::SessionRuntime::new(
        db.to_str().unwrap(),
        std::sync::Arc::clone(&runtime_a.vault),
        std::sync::Arc::clone(&runtime_a.sink),
    )
    .unwrap();
    runtime_a
        .vault()
        .put("provider-anthropic", "test-key")
        .unwrap();
    let first = runtime_a
        .start_session(project.id.as_str(), ProviderView::Anthropic, "first")
        .unwrap();
    let runner = runtime_b.open_session(&first.id).unwrap();

    let second = runtime_a
        .start_session(project.id.as_str(), ProviderView::Anthropic, "second")
        .unwrap();
    assert_ne!(second.id, first.id);
    add_message(&db, &second.id);

    drop(runner);
    drop(runtime_b);
    let reused = runtime_a
        .start_session(project.id.as_str(), ProviderView::Gemini, "reused")
        .unwrap();
    assert_eq!(reused.id, first.id);
}

#[test]
fn start_chat_session_reuses_only_empty_chats() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = project(&db, "Project");
    let project_session = runtime
        .start_session(project.id.as_str(), ProviderView::Anthropic, "project")
        .unwrap();

    let first = runtime
        .start_chat_session(ProviderView::Anthropic, "chat")
        .unwrap();
    let reused = runtime
        .start_chat_session(ProviderView::Gemini, "new-chat")
        .unwrap();
    assert_eq!(reused.id, first.id);
    assert!(reused.is_chat);
    assert_ne!(reused.id, project_session.id);

    add_message(&db, &first.id);
    let second = runtime
        .start_chat_session(ProviderView::Anthropic, "another-chat")
        .unwrap();
    assert_ne!(second.id, first.id);
    assert!(second.is_chat);
    assert_eq!(runtime.list_chat_sessions().unwrap().len(), 2);
    assert!(!runtime.load_session(&project_session.id).unwrap().is_chat);
}

#[test]
fn start_chat_session_skips_a_runner_in_another_runtime_until_it_closes() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime_a, db) = runtime_in(dir.path());
    let runtime_b = super::SessionRuntime::new(
        db.to_str().unwrap(),
        std::sync::Arc::clone(&runtime_a.vault),
        std::sync::Arc::clone(&runtime_a.sink),
    )
    .unwrap();
    runtime_a
        .vault()
        .put("provider-anthropic", "test-key")
        .unwrap();
    let first = runtime_a
        .start_chat_session(ProviderView::Anthropic, "first")
        .unwrap();
    let runner = runtime_b.open_session(&first.id).unwrap();

    let second = runtime_a
        .start_chat_session(ProviderView::Anthropic, "second")
        .unwrap();
    assert_ne!(second.id, first.id);
    add_message(&db, &second.id);

    drop(runner);
    drop(runtime_b);
    let reused = runtime_a
        .start_chat_session(ProviderView::Gemini, "reused")
        .unwrap();
    assert_eq!(reused.id, first.id);
}

#[test]
fn start_session_rejects_an_empty_model() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());

    assert!(matches!(
        runtime.start_session("missing", ProviderView::Anthropic, "  "),
        Err(SessionRuntimeError::EmptyInput)
    ));
    assert!(matches!(
        runtime.start_chat_session(ProviderView::Anthropic, "\t"),
        Err(SessionRuntimeError::EmptyInput)
    ));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The sweep fixture covers every deletion and preservation rule."
)]
fn discard_empty_sessions_deletes_old_unpinned_sessions_and_chat_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = project(&db, "Retention");
    let mut store = Store::open(&db).unwrap();
    let old = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "old".into(),
            },
            PermissionMode::Ask,
            0,
        )
        .unwrap();
    let old_chat = store
        .create_chat_session(
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "old-chat".into(),
            },
            PermissionMode::Ask,
            0,
        )
        .unwrap();
    let with_message = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "message".into(),
            },
            PermissionMode::Ask,
            0,
        )
        .unwrap();
    let pinned = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "pinned".into(),
            },
            PermissionMode::Ask,
            0,
        )
        .unwrap();
    let young = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "young".into(),
            },
            PermissionMode::Ask,
            now_ms().saturating_add(10_000),
        )
        .unwrap();
    let open = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: tether_types::Provider::Anthropic,
                model_id: "open".into(),
            },
            PermissionMode::Ask,
            0,
        )
        .unwrap();
    store
        .append_message(
            &with_message.id,
            Role::SystemNote,
            &[MessagePart::Text {
                text: "keep".into(),
            }],
            1,
        )
        .unwrap();
    store.set_session_pinned(&pinned.id, true).unwrap();
    drop(store);

    let folder = dir
        .path()
        .join("workspaces/chats")
        .join(old_chat.id.as_str());
    std::fs::create_dir_all(&folder).unwrap();
    runtime
        .vault()
        .put("provider-anthropic", "test-key")
        .unwrap();
    let runner = runtime.open_session(open.id.as_str()).unwrap();

    let deleted = runtime.discard_empty_sessions(1).unwrap();
    assert_eq!(deleted, 2);
    assert!(runtime.load_session(with_message.id.as_str()).is_ok());
    assert!(runtime.load_session(pinned.id.as_str()).is_ok());
    assert!(runtime.load_session(young.id.as_str()).is_ok());
    assert!(runtime.load_session(open.id.as_str()).is_ok());
    assert!(matches!(
        runtime.load_session(old.id.as_str()),
        Err(SessionRuntimeError::NotFound)
    ));
    assert!(matches!(
        runtime.load_session(old_chat.id.as_str()),
        Err(SessionRuntimeError::NotFound)
    ));
    assert!(!folder.exists());
    drop(runner);
}
