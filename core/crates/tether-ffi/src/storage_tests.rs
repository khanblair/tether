use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use rusqlite::Connection;
use tether_store::{BlobStore, SnapshotInput, Store, project_dir};
use tether_types::{
    MessagePart, ModelRef, PermissionMode, Provider, Role, SessionId, SessionStatus,
};

use super::storage_delete::has_enough_depth;
use super::{DeleteFilesView, RetentionView, StorageError, StorageRuntime};

struct Fixture {
    root: tempfile::TempDir,
    database: PathBuf,
    files: PathBuf,
    workspaces: PathBuf,
    runtime: Arc<StorageRuntime>,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("databases").join("tether.db");
    let files = root.path().join("files");
    let workspaces = root.path().join("workspaces");
    fs::create_dir_all(&workspaces).unwrap();
    let runtime = StorageRuntime::new(
        database.to_str().unwrap(),
        files.to_str().unwrap(),
        workspaces.to_str().unwrap(),
    )
    .unwrap();
    Fixture {
        root,
        database,
        files,
        workspaces,
        runtime,
    }
}

fn project(fixture: &Fixture, name: &str, root: Option<&Path>) -> tether_store::ProjectRecord {
    let mut store = Store::open(&fixture.database).unwrap();
    if let Some(root) = root {
        store.set_new_project_root(root.to_str()).unwrap();
    }
    let project = store.create_project(name, 1).unwrap();
    fs::create_dir_all(project_dir(&fixture.workspaces, &project)).unwrap();
    project
}

fn session(fixture: &Fixture, project: &tether_store::ProjectRecord, now: i64) -> SessionId {
    let mut store = Store::open(&fixture.database).unwrap();
    store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "fixture".into(),
            },
            PermissionMode::Ask,
            now,
        )
        .unwrap()
        .id
}

fn checkpoint(fixture: &Fixture, project: &tether_store::ProjectRecord, bytes: &[u8], now: i64) {
    let id = session(fixture, project, now);
    let mut store = Store::open(&fixture.database).unwrap();
    store.begin_turn(&id, "edit", now).unwrap();
    let message = store
        .append_message(
            &id,
            Role::Assistant,
            &[MessagePart::Text {
                text: "saved".into(),
            }],
            now,
        )
        .unwrap();
    let blobs = BlobStore::open(fixture.files.join("blobs")).unwrap();
    store
        .save_checkpoint(
            &id,
            Some(&message.id),
            &blobs,
            &[SnapshotInput {
                path: "note.txt".into(),
                content: Some(bytes.to_vec()),
            }],
            now,
        )
        .unwrap();
    store
        .set_session_status(&id, SessionStatus::Idle, now + 1)
        .unwrap();
}

fn age_blobs(fixture: &Fixture) {
    let blobs = fixture.files.join("blobs");
    for prefix in fs::read_dir(blobs).unwrap() {
        for entry in fs::read_dir(prefix.unwrap().path()).unwrap() {
            Command::new("touch")
                .args([
                    "-t",
                    "200001010000",
                    entry.unwrap().path().to_str().unwrap(),
                ])
                .status()
                .unwrap();
        }
    }
}

fn blob_file_count(fixture: &Fixture) -> usize {
    fs::read_dir(fixture.files.join("blobs"))
        .unwrap()
        .map(|prefix| fs::read_dir(prefix.unwrap().path()).unwrap().count())
        .sum()
}

fn insert_project(fixture: &Fixture, id: &str, path: &str, root: &Path) {
    Store::open(&fixture.database).unwrap();
    Connection::open(&fixture.database)
        .unwrap()
        .execute(
            "INSERT INTO projects (id, name, path, root, created_at) VALUES (?1, ?2, ?3, ?4, 1)",
            (id, id, path, root.to_str().unwrap()),
        )
        .unwrap();
}

#[test]
fn constructor_rejects_relative_and_root_paths() {
    assert!(matches!(
        StorageRuntime::new("relative.db", "/tmp/files", "/tmp/workspaces"),
        Err(StorageError::InvalidPath)
    ));
    assert!(matches!(
        StorageRuntime::new("/tmp/db", "/", "/tmp/workspaces"),
        Err(StorageError::InvalidPath)
    ));
}

#[test]
fn private_delete_removes_files_rows_orphans_and_keeps_shared_blob() {
    let fixture = fixture();
    let first = project(&fixture, "first", None);
    let second = project(&fixture, "second", None);
    checkpoint(&fixture, &first, b"orphan", 10);
    checkpoint(&fixture, &second, b"shared", 11);
    checkpoint(&fixture, &first, b"shared", 12);
    age_blobs(&fixture);
    let first_folder = project_dir(&fixture.workspaces, &first);
    fs::write(first_folder.join("file.txt"), b"project").unwrap();
    let report = fixture
        .runtime
        .delete_project(first.id.to_string(), DeleteFilesView::Delete)
        .unwrap();
    assert!(report.files_bytes_freed >= 7);
    assert!(!first_folder.exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&first.id)
            .unwrap()
            .is_none()
    );
    assert!(report.blob_files_removed >= 1);
    assert!(
        fixture
            .runtime
            .project_storage()
            .unwrap()
            .iter()
            .all(|view| { view.project_id != first.id.to_string() })
    );
    assert_eq!(
        Store::open(&fixture.database)
            .unwrap()
            .referenced_blob_hashes()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn busy_delete_leaves_folder_rows_and_blobs_untouched() {
    let fixture = fixture();
    let project = project(&fixture, "busy", None);
    let id = session(&fixture, &project, 1);
    let store = Store::open(&fixture.database).unwrap();
    store
        .set_session_status(&id, SessionStatus::Streaming, 2)
        .unwrap();
    let folder = project_dir(&fixture.workspaces, &project);
    fs::write(folder.join("file.txt"), b"keep").unwrap();
    let result = fixture
        .runtime
        .delete_project(project.id.to_string(), DeleteFilesView::Delete);
    assert!(matches!(result, Err(StorageError::Busy)));
    assert!(folder.join("file.txt").exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&project.id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn pending_trash_is_removed_and_keep_deletes_only_rows() {
    let fixture = fixture();
    let pending = fixture.workspaces.join(".trash").join("leftover");
    fs::create_dir_all(&pending).unwrap();
    fs::write(pending.join("file"), b"leftover").unwrap();
    assert_eq!(fixture.runtime.finish_pending_deletes().unwrap(), 1);
    let project = project(&fixture, "kept", None);
    let folder = project_dir(&fixture.workspaces, &project);
    fs::write(folder.join("file"), b"keep").unwrap();
    fixture
        .runtime
        .delete_project(project.id.to_string(), DeleteFilesView::Keep)
        .unwrap();
    assert!(folder.join("file").exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&project.id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn busy_external_delete_leaves_folder_and_rows_untouched() {
    let fixture = fixture();
    let external = fixture.root.path().join("ext/projects/busy");
    fs::create_dir_all(&external).unwrap();
    let project = project(&fixture, "busy-external", Some(&external));
    let id = session(&fixture, &project, 1);
    Store::open(&fixture.database)
        .unwrap()
        .set_session_status(&id, SessionStatus::Streaming, 2)
        .unwrap();
    let folder = project_dir(&fixture.workspaces, &project);
    fs::write(folder.join("file.txt"), b"keep").unwrap();
    let result = fixture
        .runtime
        .delete_project(project.id.to_string(), DeleteFilesView::Delete);
    assert!(matches!(result, Err(StorageError::Busy)));
    assert!(folder.join("file.txt").exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&project.id)
            .unwrap()
            .is_some()
    );
}

#[cfg(unix)]
#[test]
fn external_folder_that_cannot_be_removed_fails_after_its_rows_are_gone() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = fixture();
    let external = fixture.root.path().join("ext/projects/stuck");
    fs::create_dir_all(&external).unwrap();
    let project = project(&fixture, "stuck", Some(&external));
    let folder = project_dir(&fixture.workspaces, &project);
    let locked = folder.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("file"), b"stuck").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let result = fixture
        .runtime
        .delete_project(project.id.to_string(), DeleteFilesView::Delete);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(result, Err(StorageError::Io { .. })));
    assert!(locked.join("file").exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&project.id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn keep_delete_removes_the_projects_orphan_blobs() {
    let fixture = fixture();
    let first = project(&fixture, "first", None);
    let second = project(&fixture, "second", None);
    checkpoint(&fixture, &first, b"orphan", 10);
    checkpoint(&fixture, &second, b"shared", 11);
    checkpoint(&fixture, &first, b"shared", 12);
    age_blobs(&fixture);
    assert_eq!(blob_file_count(&fixture), 2);
    let first_folder = project_dir(&fixture.workspaces, &first);
    fs::write(first_folder.join("file.txt"), b"project").unwrap();
    let report = fixture
        .runtime
        .delete_project(first.id.to_string(), DeleteFilesView::Keep)
        .unwrap();
    assert!(first_folder.join("file.txt").exists());
    assert!(
        Store::open(&fixture.database)
            .unwrap()
            .load_project(&first.id)
            .unwrap()
            .is_none()
    );
    assert_eq!(report.files_bytes_freed, 0);
    assert_eq!(report.blob_files_removed, 1);
    assert!(report.blob_bytes_freed > 0);
    assert_eq!(blob_file_count(&fixture), 1);
    assert_eq!(
        Store::open(&fixture.database)
            .unwrap()
            .referenced_blob_hashes()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn an_external_folder_that_is_too_shallow_is_refused() {
    assert!(!has_enough_depth(Path::new("/a/b/c")));
    assert!(has_enough_depth(Path::new("/a/b/c/d")));
    assert!(has_enough_depth(Path::new("/storage/emulated/0/Projects")));
    assert!(!has_enough_depth(Path::new("/storage/emulated/0")));
    let fixture = fixture();
    let deep = fixture.root.path().join("ext/projects/x");
    fs::create_dir_all(&deep).unwrap();
    assert!(has_enough_depth(&fs::canonicalize(&deep).unwrap()));
}

#[test]
fn a_folder_that_holds_another_project_is_refused() {
    let fixture = fixture();
    let parent = fixture.root.path().join("ext/a-parent/work");
    fs::create_dir_all(&parent).unwrap();
    let outer = project(&fixture, "outer", Some(&parent));
    let outer_folder = project_dir(&fixture.workspaces, &outer);
    let inner = project(&fixture, "inner", Some(&outer_folder.join("inner")));
    let inner_folder = project_dir(&fixture.workspaces, &inner);
    fs::write(outer_folder.join("outer.txt"), b"outer").unwrap();
    let result = fixture
        .runtime
        .delete_project(outer.id.to_string(), DeleteFilesView::Delete);
    assert!(matches!(result, Err(StorageError::InvalidPath)));
    assert!(outer_folder.join("outer.txt").exists());
    assert!(inner_folder.exists());
    let store = Store::open(&fixture.database).unwrap();
    assert!(store.load_project(&outer.id).unwrap().is_some());
    assert!(store.load_project(&inner.id).unwrap().is_some());
}

#[test]
fn external_delete_is_in_place_and_invalid_roots_are_refused() {
    let fixture = fixture();
    let external = fixture.root.path().join("ext/projects/x");
    fs::create_dir_all(&external).unwrap();
    let project = project(&fixture, "external", Some(&external));
    let folder = project_dir(&fixture.workspaces, &project);
    fs::write(folder.join("file"), b"external").unwrap();
    let delete_result = fixture
        .runtime
        .delete_project(project.id.to_string(), DeleteFilesView::Delete);
    delete_result.unwrap();
    assert!(!folder.exists());

    insert_project(&fixture, "root", ".", Path::new("/"));
    assert!(matches!(
        fixture
            .runtime
            .delete_project("root".into(), DeleteFilesView::Delete),
        Err(StorageError::InvalidPath)
    ));
    Connection::open(&fixture.database)
        .unwrap()
        .execute("DELETE FROM projects WHERE id = 'root'", [])
        .unwrap();
    insert_project(&fixture, "ancestor", ".", fixture.files.parent().unwrap());
    assert!(matches!(
        fixture
            .runtime
            .delete_project("ancestor".into(), DeleteFilesView::Delete),
        Err(StorageError::InvalidPath)
    ));
    Connection::open(&fixture.database)
        .unwrap()
        .execute("DELETE FROM projects WHERE id = 'ancestor'", [])
        .unwrap();
    #[cfg(unix)]
    {
        let target = fixture.root.path().join("real");
        let link = fixture.root.path().join("link");
        fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        insert_project(&fixture, "symlink", ".", &link);
        assert!(matches!(
            fixture
                .runtime
                .delete_project("symlink".into(), DeleteFilesView::Delete),
            Err(StorageError::InvalidPath)
        ));
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "retention test covers settings, checkpoint, and history fixtures"
)]
fn retention_defaults_round_trip_rejects_and_applies_cutoffs() {
    let primary = fixture();
    assert_eq!(primary.runtime.retention().unwrap().checkpoint_days, 30);
    assert_eq!(primary.runtime.retention().unwrap().history_days, 0);
    primary
        .runtime
        .set_retention(RetentionView {
            checkpoint_days: 7,
            history_days: 90,
        })
        .unwrap();
    assert_eq!(primary.runtime.retention().unwrap().checkpoint_days, 7);
    assert!(matches!(
        primary.runtime.set_retention(RetentionView {
            checkpoint_days: 8,
            history_days: 90,
        }),
        Err(StorageError::InvalidSetting)
    ));
    let old = project(&primary, "old", None);
    checkpoint(&primary, &old, b"old", 0);
    let recent = project(&primary, "recent", None);
    checkpoint(&primary, &recent, b"recent", 604_800_001);
    age_blobs(&primary);
    let report = primary.runtime.apply_retention(604_800_000 + 1).unwrap();
    assert_eq!(report.checkpoints_pruned, 1);
    assert_eq!(
        Store::open(&primary.database)
            .unwrap()
            .referenced_blob_hashes()
            .unwrap()
            .len(),
        1
    );

    let history = fixture();
    history
        .runtime
        .set_retention(RetentionView {
            checkpoint_days: 0,
            history_days: 90,
        })
        .unwrap();
    let history_project = project(&history, "history", None);
    let old = session(&history, &history_project, 0);
    let running = session(&history, &history_project, 0);
    let recent = session(&history, &history_project, 7_776_000_000);
    Store::open(&history.database)
        .unwrap()
        .set_session_status(&running, SessionStatus::Streaming, 0)
        .unwrap();
    let history_report = history.runtime.apply_retention(7_776_000_001).unwrap();
    assert_eq!(history_report.sessions_deleted, 1);
    let store = Store::open(&history.database).unwrap();
    assert!(store.load_session(&old).unwrap().is_none());
    assert!(store.load_session(&running).unwrap().is_some());
    assert!(store.load_session(&recent).unwrap().is_some());
}

#[test]
fn linux_and_pack_wrappers_report_and_remove_fixture_bytes() {
    let fixture = fixture();
    fs::create_dir_all(fixture.files.join("linux/cache")).unwrap();
    fs::write(fixture.files.join("linux/cache/archive"), b"cache").unwrap();
    fs::create_dir_all(fixture.files.join("linux/rootfs/alpine.previous")).unwrap();
    fs::write(
        fixture.files.join("linux/rootfs/alpine.previous/file"),
        b"old",
    )
    .unwrap();
    assert!(fixture.runtime.linux_usage().unwrap().cache_bytes > 0);
    assert!(
        fixture
            .runtime
            .linux_remove_download_cache()
            .unwrap()
            .bytes_freed
            > 0
    );
    assert!(fixture.runtime.linux_remove_previous().unwrap().bytes_freed > 0);
    fs::create_dir_all(fixture.files.join("runtimes/node/0.9.0")).unwrap();
    fs::create_dir_all(fixture.files.join("runtimes/node/1.0.0")).unwrap();
    fs::write(fixture.files.join("runtimes/node/0.9.0/old"), b"old").unwrap();
    fs::write(fixture.files.join("runtimes/node/1.0.0/new"), b"new").unwrap();
    assert_eq!(fixture.runtime.runtime_packs_usage().unwrap().len(), 2);
    assert!(
        fixture
            .runtime
            .runtime_packs_prune_old()
            .unwrap()
            .bytes_freed
            > 0
    );
}

#[test]
fn reset_removes_private_children_database_sidecars_and_not_external_workspaces() {
    let fixture = fixture();
    let external = fixture.root.path().join("chosen");
    fs::create_dir_all(&external).unwrap();
    fs::create_dir_all(&fixture.files).unwrap();
    fs::write(fixture.files.join("cache"), b"cache").unwrap();
    Store::open(&fixture.database).unwrap();
    fs::write(fixture.database.with_file_name("tether.db-wal"), b"wal").unwrap();
    fs::write(external.join("keep"), b"keep").unwrap();
    let report = fixture.runtime.reset_all_data().unwrap();
    assert!(report.bytes_freed >= 7);
    assert!(!fixture.files.join("cache").exists());
    assert!(!fixture.database.exists());
    assert!(!fixture.database.with_file_name("tether.db-wal").exists());
    assert!(external.join("keep").exists());
    assert!(matches!(
        StorageRuntime::new("relative", "/tmp/files", "/tmp/workspaces"),
        Err(StorageError::InvalidPath)
    ));
}

#[test]
fn history_retention_removes_the_folder_of_each_deleted_chat() {
    let history = fixture();
    history
        .runtime
        .set_retention(RetentionView {
            checkpoint_days: 0,
            history_days: 90,
        })
        .unwrap();
    let model = ModelRef {
        provider: Provider::OpenAi,
        model_id: "fixture".into(),
    };
    let (old, running, recent, workspace) = {
        let mut store = Store::open(&history.database).unwrap();
        let workspace = store.chat_workspace(0).unwrap();
        let old = store
            .create_chat_session(&model, PermissionMode::Ask, 0)
            .unwrap()
            .id;
        let running = store
            .create_chat_session(&model, PermissionMode::Ask, 0)
            .unwrap()
            .id;
        store
            .set_session_status(&running, SessionStatus::Streaming, 0)
            .unwrap();
        let recent = store
            .create_chat_session(&model, PermissionMode::Ask, 7_776_000_000)
            .unwrap()
            .id;
        (old, running, recent, workspace)
    };
    let folder = |id: &SessionId| project_dir(&history.workspaces, &workspace).join(id.as_str());
    for id in [&old, &running, &recent] {
        fs::create_dir_all(folder(id)).unwrap();
        fs::write(folder(id).join("draft.md"), "draft").unwrap();
    }

    let report = history.runtime.apply_retention(7_776_000_001).unwrap();

    assert_eq!(report.sessions_deleted, 1);
    assert!(
        !folder(&old).exists(),
        "the deleted chat's folder is removed"
    );
    assert!(folder(&running).join("draft.md").exists());
    assert!(folder(&recent).join("draft.md").exists());
}

#[test]
fn storage_lists_no_chat_workspace_after_a_chat_exists() {
    let fixture = fixture();
    let project = project(&fixture, "Demo", None);
    let mut store = Store::open(&fixture.database).unwrap();
    store
        .create_chat_session(
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "fixture".into(),
            },
            PermissionMode::Ask,
            2,
        )
        .unwrap();
    let workspace = store.chat_workspace(3).unwrap();
    let rows = fixture.runtime.project_storage().unwrap();
    assert!(
        rows.iter()
            .all(|row| row.project_id != workspace.id.as_str())
    );
    assert!(rows.iter().any(|row| row.project_id == project.id.as_str()));
}
