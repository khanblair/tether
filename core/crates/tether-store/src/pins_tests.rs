//! Pin persistence and migration tests.

use rusqlite::Connection;
use tether_types::{ModelRef, PermissionMode, ProjectId, Provider, SessionId, SessionStatus};

use crate::migrations::{MIGRATIONS, apply};
use crate::{Store, StoreError};

fn new_session(store: &mut Store, project: &ProjectId) -> SessionId {
    store
        .create_session(
            project,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "model".into(),
            },
            PermissionMode::Ask,
            20,
        )
        .unwrap()
        .id
}

#[test]
fn new_sessions_and_projects_are_unpinned() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 10).unwrap();
    let session = new_session(&mut store, &project.id);

    assert!(!project.pinned);
    assert!(!store.load_project(&project.id).unwrap().unwrap().pinned);
    assert!(!store.load_session(&session).unwrap().unwrap().pinned);
}

#[test]
fn session_pin_can_be_set_and_cleared() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 10).unwrap();
    let session = new_session(&mut store, &project.id);

    store.set_session_pinned(&session, true).unwrap();
    assert!(store.load_session(&session).unwrap().unwrap().pinned);
    store.set_session_pinned(&session, false).unwrap();
    assert!(!store.load_session(&session).unwrap().unwrap().pinned);
}

#[test]
fn project_pin_can_be_set_and_cleared() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 10).unwrap();

    store.set_project_pinned(&project.id, true).unwrap();
    assert!(store.load_project(&project.id).unwrap().unwrap().pinned);
    store.set_project_pinned(&project.id, false).unwrap();
    assert!(!store.load_project(&project.id).unwrap().unwrap().pinned);
}

#[test]
fn running_session_can_be_pinned() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 10).unwrap();
    let session = new_session(&mut store, &project.id);
    store
        .set_session_status(&session, SessionStatus::Streaming, 30)
        .unwrap();

    store.set_session_pinned(&session, true).unwrap();

    assert!(store.load_session(&session).unwrap().unwrap().pinned);
}

#[test]
fn pinning_does_not_change_activity_times() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 10).unwrap();
    let session = new_session(&mut store, &project.id);
    let before_session = store.load_session(&session).unwrap().unwrap().updated_at;
    let before_project = store
        .load_project(&project.id)
        .unwrap()
        .unwrap()
        .last_activity_at;

    store.set_session_pinned(&session, true).unwrap();
    store.set_project_pinned(&project.id, true).unwrap();

    assert_eq!(
        store.load_session(&session).unwrap().unwrap().updated_at,
        before_session
    );
    assert_eq!(
        store
            .load_project(&project.id)
            .unwrap()
            .unwrap()
            .last_activity_at,
        before_project
    );
}

#[test]
fn unknown_pin_targets_are_not_found() {
    let store = Store::open_in_memory().unwrap();

    assert!(matches!(
        store.set_session_pinned(&SessionId::new("missing"), true),
        Err(StoreError::MissingSessionRow)
    ));
    assert!(matches!(
        store.set_project_pinned(&ProjectId::new("missing"), true),
        Err(StoreError::MissingProject)
    ));
}

#[test]
fn migration_twenty_five_keeps_existing_records_unpinned() {
    let mut conn = Connection::open_in_memory().unwrap();
    apply(&mut conn, &MIGRATIONS[..24]).unwrap();
    conn.execute_batch(
        "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
         INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
         VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
    )
    .unwrap();

    assert_eq!(
        apply(&mut conn, MIGRATIONS).unwrap(),
        crate::migrations::latest(MIGRATIONS)
    );

    let pins: (bool, bool) = conn
        .query_row(
            "SELECT s.pinned, p.pinned FROM sessions s JOIN projects p ON p.id = s.project_id WHERE s.id = 's'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(pins, (false, false));
}
