//! Tests for moving a chat into a project: the copy, the database change, and every refusal.

use std::fs;
use std::path::{Path, PathBuf};

use tether_store::{BlobStore, SnapshotInput, Store, project_dir};
use tether_types::SessionStatus;

use super::chat_tests::{runtime_in, tool_names_for};
use super::*;

/// The workspaces folder that the runtime uses for every project and chat folder.
fn workspaces(dir: &Path) -> PathBuf {
    dir.join("workspaces")
}

/// Creates a chat with one file and one checkpoint, and returns its id and folder.
fn chat_with_files(runtime: &SessionRuntime, dir: &Path) -> (String, PathBuf) {
    let chat = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let folder = workspaces(dir).join("chats").join(&chat.id);
    fs::create_dir_all(folder.join("docs")).unwrap();
    fs::write(folder.join("notes.md"), "draft").unwrap();
    fs::write(folder.join("docs").join("plan.md"), "plan").unwrap();
    let mut store = Store::open(&dir.join("tether.db")).unwrap();
    let blobs = BlobStore::open(dir.join("blobs")).unwrap();
    store
        .save_checkpoint(
            &SessionId::new(&chat.id),
            None,
            &blobs,
            &[SnapshotInput {
                path: PathBuf::from("notes.md"),
                content: Some(b"before".to_vec()),
            }],
            5,
        )
        .unwrap();
    (chat.id, folder)
}

fn target_project(dir: &Path, name: &str) -> (String, PathBuf) {
    let mut store = Store::open(&dir.join("tether.db")).unwrap();
    let project = store.create_project(name, 1).unwrap();
    let folder = project_dir(&workspaces(dir), &project);
    fs::create_dir_all(&folder).unwrap();
    (project.id.to_string(), folder)
}

fn copied_folder(target: &Path, chat_id: &str) -> PathBuf {
    target.join(format!("from-chat-{}", chat_id[..8].to_lowercase()))
}

#[test]
fn move_copies_files_and_makes_a_project_session() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let (chat_id, chat_folder) = chat_with_files(&runtime, dir.path());
    let (project_id, target) = target_project(dir.path(), "Target");

    let moved = runtime
        .move_session_to_project(&chat_id, &project_id)
        .unwrap();

    assert!(!moved.is_chat);
    assert_eq!(moved.project_id, project_id);
    let copy = copied_folder(&target, &chat_id);
    assert_eq!(fs::read_to_string(copy.join("notes.md")).unwrap(), "draft");
    assert_eq!(
        fs::read_to_string(copy.join("docs").join("plan.md")).unwrap(),
        "plan"
    );
    assert!(
        !chat_folder.exists(),
        "the chat folder is removed after the move"
    );
    let store = Store::open(&db).unwrap();
    let session = SessionId::new(&chat_id);
    assert_eq!(store.list_checkpoints(&session).unwrap().len(), 0);
    let messages = store.messages(&session).unwrap();
    assert_eq!(
        messages.last().map(|m| m.role),
        Some(tether_types::Role::SystemNote)
    );
    assert!(!runtime.load_session(&chat_id).unwrap().is_chat);
    assert!(
        runtime
            .list_chat_sessions()
            .unwrap()
            .iter()
            .all(|chat| chat.id != chat_id)
    );
    let listed = runtime.list_sessions(project_id.clone()).unwrap();
    assert!(listed.iter().any(|session| session.id == chat_id));
}

#[test]
fn a_moved_chat_gets_the_project_tool_list() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let (chat_id, _folder) = chat_with_files(&runtime, dir.path());
    let before = tool_names_for(&db, &workspaces(dir.path()), &SessionId::new(&chat_id));
    assert!(!before.contains(&"run".to_owned()));
    let (project_id, _target) = target_project(dir.path(), "Target");
    runtime
        .move_session_to_project(&chat_id, &project_id)
        .unwrap();
    let after = tool_names_for(&db, &workspaces(dir.path()), &SessionId::new(&chat_id));
    for expected in [
        "run",
        "git_init",
        "github_repo_create",
        "environment",
        "process_list",
        "artifact_create",
        "artifact_update",
        "artifact_read",
    ] {
        assert!(
            after.contains(&expected.to_owned()),
            "missing {expected}: {after:?}"
        );
    }
}

#[test]
fn a_busy_chat_is_refused_and_nothing_is_copied() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let (chat_id, chat_folder) = chat_with_files(&runtime, dir.path());
    let (project_id, target) = target_project(dir.path(), "Target");
    Store::open(&db)
        .unwrap()
        .set_session_status(&SessionId::new(&chat_id), SessionStatus::Requesting, 6)
        .unwrap();

    assert!(matches!(
        runtime.move_session_to_project(&chat_id, &project_id),
        Err(SessionRuntimeError::Busy)
    ));
    assert!(chat_folder.join("notes.md").exists());
    assert!(!copied_folder(&target, &chat_id).exists());
    assert!(runtime.load_session(&chat_id).unwrap().is_chat);
}

#[test]
fn a_missing_or_archived_target_leaves_the_chat_folder_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let (chat_id, chat_folder) = chat_with_files(&runtime, dir.path());
    assert!(matches!(
        runtime.move_session_to_project(&chat_id, "no-such-project"),
        Err(SessionRuntimeError::NotFound)
    ));
    let (archived_id, archived_folder) = target_project(dir.path(), "Archived");
    Store::open(&db)
        .unwrap()
        .mark_project_archived(
            &tether_types::ProjectId::new(&archived_id),
            9,
            "a.zip",
            "abc",
            1,
        )
        .unwrap();
    assert!(matches!(
        runtime.move_session_to_project(&chat_id, &archived_id),
        Err(SessionRuntimeError::ProjectArchived)
    ));
    assert!(chat_folder.join("notes.md").exists());
    assert!(!copied_folder(&archived_folder, &chat_id).exists());
    assert!(runtime.load_session(&chat_id).unwrap().is_chat);
}

#[test]
fn a_project_session_cannot_be_moved() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let (project_id, target) = target_project(dir.path(), "Source");
    let session = runtime
        .create_session(&project_id, ProviderView::Anthropic, "saved")
        .unwrap();
    let (other_id, _other) = target_project(dir.path(), "Other");
    assert!(matches!(
        runtime.move_session_to_project(&session.id, &other_id),
        Err(SessionRuntimeError::NotAChat)
    ));
    assert!(!copied_folder(&target, &session.id).exists());
}

#[test]
fn a_symlink_in_the_chat_folder_is_not_copied_or_followed() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let (chat_id, chat_folder) = chat_with_files(&runtime, dir.path());
    let outside = dir.path().join("outside.txt");
    fs::write(&outside, "keep").unwrap();
    std::os::unix::fs::symlink(&outside, chat_folder.join("link.txt")).unwrap();
    let (project_id, target) = target_project(dir.path(), "Target");

    runtime
        .move_session_to_project(&chat_id, &project_id)
        .unwrap();

    let copy = copied_folder(&target, &chat_id);
    assert!(copy.join("notes.md").exists());
    assert!(!copy.join("link.txt").exists());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "keep");
}

#[test]
fn an_existing_copy_folder_gets_a_numbered_name() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let (chat_id, _folder) = chat_with_files(&runtime, dir.path());
    let (project_id, target) = target_project(dir.path(), "Target");
    let first = copied_folder(&target, &chat_id);
    fs::create_dir_all(&first).unwrap();
    fs::write(first.join("old.md"), "older").unwrap();

    runtime
        .move_session_to_project(&chat_id, &project_id)
        .unwrap();

    let second = PathBuf::from(format!("{}-2", first.display()));
    assert_eq!(
        fs::read_to_string(second.join("notes.md")).unwrap(),
        "draft"
    );
    assert_eq!(fs::read_to_string(first.join("old.md")).unwrap(), "older");
    assert!(!first.join("notes.md").exists());
}

#[test]
fn a_chat_without_a_folder_moves_with_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let chat = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let (project_id, target) = target_project(dir.path(), "Target");
    let moved = runtime
        .move_session_to_project(&chat.id, &project_id)
        .unwrap();
    assert!(!moved.is_chat);
    assert!(!copied_folder(&target, &chat.id).exists());
}
