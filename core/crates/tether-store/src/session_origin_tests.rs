use tether_types::{MessagePart, ModelRef, PermissionMode, Provider, SessionId};

use crate::{SessionOrigin, Store, sessions_tests::seed_project};

fn model() -> ModelRef {
    ModelRef {
        provider: Provider::Anthropic,
        model_id: "test-model".into(),
    }
}

fn origin(store: &Store, session_id: &SessionId) -> String {
    store
        .conn
        .query_row(
            "SELECT origin FROM sessions WHERE id = ?1",
            [session_id.as_str()],
            |row| row.get(0),
        )
        .unwrap()
}

#[expect(
    clippy::too_many_lines,
    reason = "The fixture checks every user-visible session list and preserves id loading."
)]
#[test]
fn scheduled_sessions_stay_loadable_and_out_of_user_lists() {
    let mut store = Store::open_in_memory().unwrap();
    let project = seed_project(&store);
    let user = store
        .create_session(&project, &model(), PermissionMode::Ask, 10)
        .unwrap();
    let scheduled = store
        .create_session_with_origin(
            &project,
            &model(),
            PermissionMode::Ask,
            20,
            SessionOrigin::Schedule,
        )
        .unwrap();
    store.begin_turn(&user.id, "needle from user", 30).unwrap();
    store
        .begin_turn(&scheduled.id, "needle from schedule", 40)
        .unwrap();
    store
        .append_message(
            &scheduled.id,
            tether_types::Role::Assistant,
            &[MessagePart::Text {
                text: "scheduled reply".into(),
            }],
            41,
        )
        .unwrap();
    store
        .set_session_status(&scheduled.id, tether_types::SessionStatus::Idle, 42)
        .unwrap();

    assert_eq!(origin(&store, &user.id), "user");
    assert_eq!(origin(&store, &scheduled.id), "schedule");
    assert_eq!(
        store.load_session(&scheduled.id).unwrap().unwrap().origin,
        SessionOrigin::Schedule
    );
    assert_eq!(store.messages(&scheduled.id).unwrap().len(), 2);
    assert_eq!(
        store.load_session(&scheduled.id).unwrap().unwrap().id,
        scheduled.id
    );
    assert_eq!(
        store
            .list_sessions(&project)
            .unwrap()
            .into_iter()
            .map(|session| session.id)
            .collect::<Vec<_>>(),
        vec![user.id.clone()]
    );
    assert_eq!(
        store
            .search_sessions(&project, "needle")
            .unwrap()
            .into_iter()
            .map(|session| session.id)
            .collect::<Vec<_>>(),
        vec![user.id.clone()]
    );
    let hits = store.session_search("needle", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session_id, user.id);

    store.set_session_archived(&scheduled.id, true).unwrap();
    assert_eq!(store.list_archived_sessions(&project).unwrap(), Vec::new());
}

#[test]
fn scheduled_sessions_do_not_change_project_activity_or_storage_counts() {
    let mut store = Store::open_in_memory().unwrap();
    let mixed = store.create_project("Mixed", 100).unwrap();
    let user = store
        .create_session(&mixed.id, &model(), PermissionMode::Ask, 101)
        .unwrap();
    store
        .create_session_with_origin(
            &mixed.id,
            &model(),
            PermissionMode::Ask,
            102,
            SessionOrigin::Schedule,
        )
        .unwrap();
    store
        .set_session_status(&user.id, tether_types::SessionStatus::Idle, 103)
        .unwrap();

    let mixed_loaded = store.load_project(&mixed.id).unwrap().unwrap();
    assert_eq!(mixed_loaded.session_count, 1);
    assert_eq!(mixed_loaded.last_activity_at, 103);
    assert_eq!(
        store
            .project_storage()
            .unwrap()
            .into_iter()
            .find(|row| row.project_id == mixed.id)
            .unwrap()
            .session_count,
        1
    );

    let only_scheduled = store.create_project("Scheduled only", 200).unwrap();
    store
        .create_session_with_origin(
            &only_scheduled.id,
            &model(),
            PermissionMode::Ask,
            201,
            SessionOrigin::Schedule,
        )
        .unwrap();
    let loaded = store.load_project(&only_scheduled.id).unwrap().unwrap();
    assert_eq!(loaded.session_count, 0);
    assert_eq!(loaded.last_activity_at, 200);
}

#[test]
fn marking_sessions_scheduled_is_idempotent_and_preserves_session_state() {
    let mut store = Store::open_in_memory().unwrap();
    let project = seed_project(&store);
    let session = store
        .create_session(&project, &model(), PermissionMode::Ask, 100)
        .unwrap();
    let before = store.load_session(&session.id).unwrap().unwrap();

    store
        .mark_sessions_scheduled(&[
            session.id.clone(),
            SessionId::new("unknown"),
            session.id.clone(),
        ])
        .unwrap();
    let marked = store.load_session(&session.id).unwrap().unwrap();
    assert_eq!(origin(&store, &session.id), "schedule");
    assert_eq!(marked.status, before.status);
    assert_eq!(marked.updated_at, before.updated_at);

    store
        .mark_sessions_scheduled(std::slice::from_ref(&session.id))
        .unwrap();
    assert_eq!(origin(&store, &session.id), "schedule");
    assert!(
        store
            .load_session(&SessionId::new("unknown"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn session_origins_parse_the_schema_text() {
    assert_eq!(SessionOrigin::User.as_str(), "user");
    assert_eq!(SessionOrigin::Schedule.as_str(), "schedule");
    assert_eq!(SessionOrigin::parse("user"), Some(SessionOrigin::User));
    assert_eq!(
        SessionOrigin::parse("schedule"),
        Some(SessionOrigin::Schedule)
    );
    assert_eq!(SessionOrigin::parse("other"), None);
}
