use tether_types::{ProjectId, SessionId};

use crate::{Store, StoreError};

#[test]
fn retention_settings_have_decided_defaults_and_round_trip() {
    let mut store = Store::open_in_memory().unwrap();
    assert_eq!(store.checkpoint_retention_days().unwrap(), 30);
    assert_eq!(store.history_retention_days().unwrap(), 0);
    store.set_checkpoint_retention_days(7).unwrap();
    store.set_history_retention_days(365).unwrap();
    assert_eq!(store.checkpoint_retention_days().unwrap(), 7);
    assert_eq!(store.history_retention_days().unwrap(), 365);
}

#[test]
fn retention_settings_reject_values_outside_their_lists() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(matches!(
        store.set_checkpoint_retention_days(5),
        Err(StoreError::InvalidSetting)
    ));
    assert!(matches!(
        store.set_history_retention_days(400),
        Err(StoreError::InvalidSetting)
    ));
}

#[test]
fn old_session_deletion_keeps_running_and_newer_sessions() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('old', 'p', 'openai', 'm', 'ask', 'idle', 1, 10),
                    ('running', 'p', 'openai', 'm', 'ask', 'running_tool', 1, 10),
                    ('new', 'p', 'openai', 'm', 'ask', 'idle', 1, 100);",
        )
        .unwrap();
    assert_eq!(store.delete_sessions_older_than(50).unwrap(), 1);
    assert!(
        store
            .load_session(&SessionId::new("old"))
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .load_session(&SessionId::new("running"))
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .load_session(&SessionId::new("new"))
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .project_has_running_session(&ProjectId::new("p"))
            .unwrap()
    );
}

#[test]
fn checkpoint_pruning_marks_old_files_and_keeps_shared_newer_blobs_referenced() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);
             INSERT INTO checkpoints (id, session_id, created_at)
             VALUES ('old', 's', 10), ('new', 's', 20);
             INSERT INTO checkpoint_files (checkpoint_id, path, blob_hash, existed)
             VALUES ('old', 'shared', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 1),
                    ('old', 'unique', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 1),
                    ('new', 'shared', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 1);",
        )
        .unwrap();

    assert_eq!(store.prune_checkpoint_files_older_than(15).unwrap(), 2);
    let old = store.load_checkpoint("old").unwrap().unwrap();
    let new = store.load_checkpoint("new").unwrap().unwrap();
    assert!(old.files.iter().all(|file| file.pruned));
    assert!(!new.files[0].pruned);
    assert_eq!(
        old.files[0].blob_hash.as_deref(),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert_eq!(
        store.referenced_blob_hashes().unwrap(),
        std::collections::HashSet::from([
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned()
        ])
    );
    assert_eq!(store.prune_checkpoint_files_older_than(15).unwrap(), 0);
}

#[test]
fn chat_session_ids_older_than_match_what_deletion_removes() {
    let mut store = Store::open_in_memory().unwrap();
    let model = tether_types::ModelRef {
        provider: tether_types::Provider::Anthropic,
        model_id: "retention".into(),
    };
    let old_chat = store
        .create_chat_session(&model, tether_types::PermissionMode::Ask, 10)
        .unwrap()
        .id;
    let running_chat = store
        .create_chat_session(&model, tether_types::PermissionMode::Ask, 10)
        .unwrap()
        .id;
    let project = store.create_project("Demo", 1).unwrap();
    store
        .create_session(&project.id, &model, tether_types::PermissionMode::Ask, 10)
        .unwrap();
    store
        .conn
        .execute(
            "UPDATE sessions SET status = 'streaming' WHERE id = ?1",
            [running_chat.as_str()],
        )
        .unwrap();
    let ids = store.chat_session_ids_older_than(50).unwrap();
    assert_eq!(ids, vec![old_chat.clone()]);
    assert_eq!(store.delete_sessions_older_than(50).unwrap(), 2);
    assert!(store.load_session(&old_chat).unwrap().is_none());
    assert!(store.load_session(&running_chat).unwrap().is_some());
}
