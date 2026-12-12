//! Session Bypass reminder tests.

use tether_types::{ModelRef, PermissionMode, Provider, SessionId};

use crate::{Store, StoreError};

fn new_session(store: &mut Store) -> SessionId {
    let project = store.create_project("Demo", 10).unwrap();
    store
        .create_session(
            &project.id,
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
fn new_session_has_no_saved_bypass() {
    let mut store = Store::open_in_memory().unwrap();
    let session = new_session(&mut store);

    assert!(!store.session_bypass(&session).unwrap());
}

#[test]
fn saved_bypass_persists_without_changing_activity_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tether.db");
    let session = {
        let mut store = Store::open(&path).unwrap();
        let session = new_session(&mut store);
        let before = store.load_session(&session).unwrap().unwrap().updated_at;

        store.set_session_bypass(&session, true).unwrap();

        assert_eq!(
            store.load_session(&session).unwrap().unwrap().updated_at,
            before
        );
        assert!(store.session_bypass(&session).unwrap());
        session
    };

    let store = Store::open(&path).unwrap();
    assert!(store.session_bypass(&session).unwrap());
}

#[test]
fn saving_a_real_mode_clears_saved_bypass() {
    let mut store = Store::open_in_memory().unwrap();
    let session = new_session(&mut store);
    store.set_session_bypass(&session, true).unwrap();

    store
        .set_session_mode(&session, PermissionMode::Ask, 30)
        .unwrap();

    assert!(!store.session_bypass(&session).unwrap());
}

#[test]
fn saving_bypass_mode_is_rejected_and_keeps_the_saved_flag() {
    let mut store = Store::open_in_memory().unwrap();
    let session = new_session(&mut store);
    store.set_session_bypass(&session, true).unwrap();

    assert!(matches!(
        store.set_session_mode(&session, PermissionMode::Bypass, 30),
        Err(StoreError::BypassNeedsConfirmation)
    ));
    assert!(store.session_bypass(&session).unwrap());
    assert_eq!(
        store.load_session(&session).unwrap().unwrap().mode,
        PermissionMode::Ask
    );
}

#[test]
fn unknown_session_bypass_targets_are_not_found() {
    let store = Store::open_in_memory().unwrap();
    let id = SessionId::new("missing");

    assert!(matches!(
        store.set_session_bypass(&id, true),
        Err(StoreError::MissingSessionRow)
    ));
    assert!(matches!(
        store.session_bypass(&id),
        Err(StoreError::MissingSessionRow)
    ));
}
