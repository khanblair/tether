use tether_types::{ModelRef, PermissionMode, Provider};

use crate::{ProjectKind, Store, StoreError};

fn model() -> ModelRef {
    ModelRef {
        provider: Provider::Anthropic,
        model_id: "chat-model".into(),
    }
}

fn chat_row_count(store: &Store) -> i64 {
    store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE kind = 'chat'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn chat_workspace_is_created_once_and_is_a_chat_row() {
    let mut store = Store::open_in_memory().unwrap();
    let first = store.chat_workspace(100).unwrap();
    let second = store.chat_workspace(200).unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(first.name, "Chats");
    assert_eq!(first.path, "chats");
    assert_eq!(first.kind, ProjectKind::Chat);
    assert_eq!(first.default_model_id, None);
    assert_eq!(chat_row_count(&store), 1);
    let loaded = store.load_project(&first.id).unwrap().unwrap();
    assert_eq!(loaded.kind, ProjectKind::Chat);
}

#[test]
fn chat_workspace_returns_an_existing_chat_row_without_inserting() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute(
            "INSERT INTO projects (id, name, path, created_at, kind)
             VALUES ('existing', 'Chats', 'chats', 1, 'chat')",
            [],
        )
        .unwrap();
    let workspace = store.chat_workspace(100).unwrap();
    assert_eq!(workspace.id.as_str(), "existing");
    assert_eq!(chat_row_count(&store), 1);
}

#[test]
fn list_projects_hides_the_chat_workspace_but_load_project_finds_it() {
    let mut store = Store::open_in_memory().unwrap();
    let workspace = store.chat_workspace(100).unwrap();
    assert_eq!(store.list_projects().unwrap().len(), 0);
    let loaded = store.load_project(&workspace.id).unwrap();
    assert_eq!(loaded.map(|p| p.kind), Some(ProjectKind::Chat));
    let project = store.create_project("Real", 101).unwrap();
    assert_eq!(store.list_projects().unwrap(), vec![project]);
}

#[test]
fn a_second_chat_row_cannot_be_inserted_by_sql() {
    let mut store = Store::open_in_memory().unwrap();
    store.chat_workspace(100).unwrap();
    let error = store
        .conn
        .execute(
            "INSERT INTO projects (id, name, path, created_at, kind)
             VALUES ('other', 'Other', 'other-chat', 1, 'chat')",
            [],
        )
        .unwrap_err();
    assert!(error.to_string().contains("projects.kind"), "{error}");
}

#[test]
fn a_project_named_chats_is_a_normal_project() {
    let mut store = Store::open_in_memory().unwrap();
    store.chat_workspace(100).unwrap();
    let project = store.create_project("Chats", 101).unwrap();
    assert_eq!(project.kind, ProjectKind::Project);
    assert_ne!(project.path, "chats");
    assert_eq!(store.list_projects().unwrap(), vec![project]);
}

#[test]
fn no_project_path_can_equal_the_chat_workspace_path() {
    let mut store = Store::open_in_memory().unwrap();
    for name in ["chats", "Chats", "CHATS", " chats ", "chats-", "!!!", "a"] {
        let project = store.create_project(name, 1).unwrap();
        assert_ne!(project.path, "chats", "name {name:?}");
    }
}

#[test]
fn create_chat_session_is_listed_as_a_chat_and_not_as_a_project() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Real", 100).unwrap();
    let project_session = store
        .create_session(&project.id, &model(), PermissionMode::Ask, 101)
        .unwrap();
    let chat = store
        .create_chat_session(&model(), PermissionMode::Ask, 102)
        .unwrap();
    let workspace = store.chat_workspace(103).unwrap();
    assert_eq!(chat.project_id, workspace.id);
    let chat_ids: Vec<_> = store
        .list_chat_sessions()
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(chat_ids, vec![chat.id]);
    let project_ids: Vec<_> = store
        .list_sessions(&project.id)
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(project_ids, vec![project_session.id]);
    let project_ids: Vec<_> = store
        .list_projects()
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(project_ids, vec![project.id]);
}

#[test]
fn bypass_is_refused_for_a_chat_and_creates_no_workspace() {
    let mut store = Store::open_in_memory().unwrap();
    let error = store
        .create_chat_session(&model(), PermissionMode::Bypass, 1)
        .unwrap_err();
    assert!(matches!(error, StoreError::BypassNeedsConfirmation));
    assert_eq!(chat_row_count(&store), 0);
}

#[test]
fn list_chat_sessions_on_a_fresh_database_creates_no_row() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(store.list_chat_sessions().unwrap().len(), 0);
    assert_eq!(store.list_archived_chat_sessions().unwrap().len(), 0);
    assert_eq!(chat_row_count(&store), 0);
}

#[test]
fn pinned_and_archived_chat_sessions_follow_the_session_rules() {
    let mut store = Store::open_in_memory().unwrap();
    let pinned = store
        .create_chat_session(&model(), PermissionMode::Ask, 100)
        .unwrap();
    let archived = store
        .create_chat_session(&model(), PermissionMode::Ask, 200)
        .unwrap();
    store.set_session_pinned(&pinned.id, true).unwrap();
    store.set_session_archived(&archived.id, true).unwrap();

    let active = store.list_chat_sessions().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].id, pinned.id);
    assert!(active[0].pinned);

    let archived_list = store.list_archived_chat_sessions().unwrap();
    assert_eq!(archived_list.len(), 1);
    assert_eq!(archived_list[0].id, archived.id);
}

#[test]
fn protected_operations_refuse_the_chat_workspace() {
    let mut store = Store::open_in_memory().unwrap();
    let workspace = store.chat_workspace(100).unwrap();
    assert!(matches!(
        store.delete_project(&workspace.id),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(matches!(
        store.delete_project_data(&workspace.id),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(matches!(
        store.mark_project_archived(&workspace.id, 1, "chats.zip", "sha", 1),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(matches!(
        store.clear_project_archive(&workspace.id),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(matches!(
        store.set_project_defaults(&workspace.id, Some(model()), Some(PermissionMode::Ask)),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(matches!(
        store.set_project_defaults(&workspace.id, None, None),
        Err(StoreError::ChatWorkspaceProtected)
    ));
    assert!(store.load_project(&workspace.id).unwrap().is_some());
}

#[test]
fn project_storage_lists_no_chat_workspace() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Demo", 1).unwrap();
    store
        .create_chat_session(&model(), PermissionMode::Ask, 3)
        .unwrap();
    let workspace = store.chat_workspace(4).unwrap();
    let storage = store.project_storage().unwrap();
    assert!(storage.iter().all(|row| row.project_id != workspace.id));
    assert!(storage.iter().any(|row| row.project_id == project.id));
}
