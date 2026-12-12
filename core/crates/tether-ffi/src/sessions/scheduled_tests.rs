use super::chat_tests::{model, runtime_in};
use super::{ProviderView, SessionRuntimeError};
use tether_store::Store;
use tether_types::{PermissionMode, SessionStatus};

fn origin_of(db: &std::path::Path, id: &str) -> String {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("SELECT origin FROM sessions WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn a_scheduled_session_has_the_schedule_origin_and_a_normal_one_the_user_origin() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = Store::open(&db)
        .unwrap()
        .create_project("Project", 1)
        .unwrap();

    let user = runtime
        .create_session(project.id.as_str(), ProviderView::Anthropic, "user-model")
        .unwrap();
    let scheduled = runtime
        .create_scheduled_session(project.id.as_str(), ProviderView::Anthropic, "run-model")
        .unwrap();

    assert_eq!(origin_of(&db, &user.id), "user");
    assert_eq!(origin_of(&db, &scheduled.id), "schedule");
    let listed: Vec<String> = runtime
        .list_sessions(project.id.as_str().into())
        .unwrap()
        .into_iter()
        .map(|session| session.id)
        .collect();
    assert_eq!(listed, [user.id]);
    assert_eq!(
        runtime.load_session(&scheduled.id).unwrap().id,
        scheduled.id
    );
}

#[test]
fn a_scheduled_session_is_never_an_unused_session_reused() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = Store::open(&db)
        .unwrap()
        .create_project("Project", 1)
        .unwrap();
    let empty = runtime
        .create_session(project.id.as_str(), ProviderView::Anthropic, "model")
        .unwrap();

    let scheduled = runtime
        .create_scheduled_session(project.id.as_str(), ProviderView::Anthropic, "model")
        .unwrap();

    assert_ne!(scheduled.id, empty.id);
    assert_eq!(origin_of(&db, &empty.id), "user");
}

#[test]
fn a_scheduled_session_needs_a_model() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = Store::open(&db)
        .unwrap()
        .create_project("Project", 1)
        .unwrap();

    let result =
        runtime.create_scheduled_session(project.id.as_str(), ProviderView::Anthropic, " ");

    assert!(matches!(result, Err(SessionRuntimeError::EmptyInput)));
}

#[test]
fn a_scheduled_chat_is_hidden_from_chats_without_reusing_an_empty_chat() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());

    let first = runtime
        .create_scheduled_chat_session(ProviderView::Anthropic, "scheduled-model")
        .unwrap();
    let second = runtime
        .create_scheduled_chat_session(ProviderView::Anthropic, "scheduled-model")
        .unwrap();
    let normal = runtime
        .create_chat_session(ProviderView::Anthropic, "chat-model")
        .unwrap();

    assert_eq!(origin_of(&db, &first.id), "schedule");
    assert!(first.is_chat);
    assert!(runtime.load_session(&first.id).unwrap().is_chat);
    assert_ne!(first.id, second.id);

    let listed = runtime.list_chat_sessions().unwrap();
    assert!(listed.iter().any(|session| session.id == normal.id));
    assert!(
        listed
            .iter()
            .all(|session| { session.id != first.id && session.id != second.id })
    );
}

#[test]
fn a_scheduled_chat_needs_a_model() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());

    let result = runtime.create_scheduled_chat_session(ProviderView::Anthropic, " ");

    assert!(matches!(result, Err(SessionRuntimeError::EmptyInput)));
}

#[test]
fn marking_hides_an_existing_session_keeps_its_state_and_skips_unknown_ids() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let mut store = Store::open(&db).unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let session = store
        .create_session(&project.id, &model(), PermissionMode::Ask, 10)
        .unwrap();
    drop(store);

    runtime
        .mark_sessions_scheduled(vec![session.id.as_str().into(), "unknown".into()])
        .unwrap();
    runtime
        .mark_sessions_scheduled(vec![session.id.as_str().into()])
        .unwrap();

    let marked = Store::open(&db)
        .unwrap()
        .load_session(&session.id)
        .unwrap()
        .unwrap();
    assert_eq!(marked.status, SessionStatus::Idle);
    assert_eq!(marked.updated_at, 10);
    assert_eq!(origin_of(&db, session.id.as_str()), "schedule");
    assert!(
        runtime
            .list_sessions(project.id.as_str().into())
            .unwrap()
            .is_empty()
    );
}
