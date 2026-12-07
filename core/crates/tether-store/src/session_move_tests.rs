use rusqlite::params;
use tether_types::{MessagePart, ModelRef, PermissionMode, ProjectId, Provider, Role, SessionId};

use crate::{ProjectKind, Store, StoreError, chat_move_folder_name};

fn model() -> ModelRef {
    ModelRef {
        provider: Provider::Anthropic,
        model_id: "move-model".into(),
    }
}

fn chat(store: &mut Store) -> SessionId {
    store
        .create_chat_session(&model(), PermissionMode::Ask, 3)
        .unwrap()
        .id
}

fn project(store: &mut Store, name: &str) -> ProjectId {
    store.create_project(name, 1).unwrap().id
}

/// Saves one checkpoint with one file row for the session, as a chat edit would.
fn add_checkpoint(store: &Store, session: &SessionId) {
    store
        .conn
        .execute(
            "INSERT INTO checkpoints (id, session_id, created_at) VALUES ('cp-move', ?1, 5)",
            [session.as_str()],
        )
        .unwrap();
    store
        .conn
        .execute(
            "INSERT INTO checkpoint_files (checkpoint_id, path, blob_hash, existed)
             VALUES ('cp-move', 'notes.md', NULL, 0)",
            [],
        )
        .unwrap();
}

fn checkpoint_count(store: &Store, session: &SessionId) -> i64 {
    store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM checkpoints WHERE session_id = ?1",
            params![session.as_str()],
            |row| row.get(0),
        )
        .unwrap()
}

fn file_row_count(store: &Store) -> i64 {
    store
        .conn
        .query_row("SELECT COUNT(*) FROM checkpoint_files", [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn folder_name_uses_the_first_eight_characters_in_lower_case() {
    let session = SessionId::new("01KJXQ3ABCDEFGHJKMNPQRSTVW");
    assert_eq!(chat_move_folder_name(&session), "from-chat-01kjxq3a");
}

#[test]
fn move_sets_the_project_drops_checkpoints_and_adds_one_note() {
    let mut store = Store::open_in_memory().unwrap();
    let session = chat(&mut store);
    let target = project(&mut store, "Target");
    add_checkpoint(&store, &session);
    assert_eq!(file_row_count(&store), 1);

    store
        .move_chat_session_to_project(&session, &target, 50)
        .unwrap();

    let moved = store.load_session(&session).unwrap().unwrap();
    assert_eq!(moved.project_id, target);
    assert_eq!(moved.updated_at, 3, "a move keeps the activity time");
    assert_eq!(checkpoint_count(&store, &session), 0);
    assert_eq!(file_row_count(&store), 0);
    let messages = store.messages(&session).unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].role, Role::SystemNote);
    assert_eq!(
        messages[0].parts,
        vec![MessagePart::Text {
            text: format!(
                "This chat moved to a project. Your earlier files are now in the folder \"{}\".",
                chat_move_folder_name(&session)
            ),
        }]
    );
}

#[test]
fn move_refuses_a_project_session() {
    let mut store = Store::open_in_memory().unwrap();
    let source = project(&mut store, "Source");
    let session = store
        .create_session(&source, &model(), PermissionMode::Ask, 2)
        .unwrap()
        .id;
    let target = project(&mut store, "Target");
    assert!(matches!(
        store.move_chat_session_to_project(&session, &target, 50),
        Err(StoreError::SessionNotChat)
    ));
    assert_eq!(
        store.load_session(&session).unwrap().unwrap().project_id,
        source
    );
}

#[test]
fn move_refuses_a_busy_chat_and_changes_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let session = chat(&mut store);
    let workspace = session_project(&store, &session);
    let target = project(&mut store, "Target");
    add_checkpoint(&store, &session);
    store
        .conn
        .execute(
            "UPDATE sessions SET status = 'requesting' WHERE id = ?1",
            [session.as_str()],
        )
        .unwrap();
    assert!(matches!(
        store.move_chat_session_to_project(&session, &target, 50),
        Err(StoreError::SessionBusy)
    ));
    assert_eq!(checkpoint_count(&store, &session), 1);
    assert_eq!(store.messages(&session).unwrap().len(), 0);
    assert_eq!(session_project(&store, &session), workspace);
}

fn session_project(store: &Store, session: &SessionId) -> ProjectId {
    store.load_session(session).unwrap().unwrap().project_id
}

#[test]
fn move_refuses_an_archived_chat() {
    let mut store = Store::open_in_memory().unwrap();
    let session = chat(&mut store);
    let target = project(&mut store, "Target");
    store
        .conn
        .execute(
            "UPDATE sessions SET archived = 1 WHERE id = ?1",
            [session.as_str()],
        )
        .unwrap();
    assert!(matches!(
        store.move_chat_session_to_project(&session, &target, 50),
        Err(StoreError::SessionArchived)
    ));
}

#[test]
fn move_refuses_a_missing_target_and_the_chat_workspace() {
    let mut store = Store::open_in_memory().unwrap();
    let session = chat(&mut store);
    let workspace = store.chat_workspace(4).unwrap().id;
    assert!(matches!(
        store.move_chat_session_to_project(&session, &ProjectId::new("nope"), 50),
        Err(StoreError::MissingProject)
    ));
    assert!(matches!(
        store.move_chat_session_to_project(&session, &workspace, 50),
        Err(StoreError::MissingProject)
    ));
    assert_eq!(session_project(&store, &session), workspace);
    assert_eq!(store.list_chat_sessions().unwrap().len(), 1);
    assert_eq!(
        store.load_project(&workspace).unwrap().unwrap().kind,
        ProjectKind::Chat
    );
}

#[test]
fn move_refuses_an_archived_target_project() {
    let mut store = Store::open_in_memory().unwrap();
    let session = chat(&mut store);
    let target = project(&mut store, "Target");
    store
        .mark_project_archived(&target, 9, "target.zip", "abc", 1)
        .unwrap();
    assert!(matches!(
        store.move_chat_session_to_project(&session, &target, 50),
        Err(StoreError::ProjectArchived)
    ));
}

#[test]
fn move_of_an_unknown_session_is_missing() {
    let mut store = Store::open_in_memory().unwrap();
    let target = project(&mut store, "Target");
    assert!(matches!(
        store.move_chat_session_to_project(&SessionId::new("ghost"), &target, 50),
        Err(StoreError::MissingSessionRow)
    ));
}
