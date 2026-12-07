use std::fs::{self, File};
use std::path::Path;

use rusqlite::Connection;
use tether_artifacts::{
    ArtifactKind, ArtifactPayload, ArtifactStore, DocBlock, DocPayload, TextFormat, TextPayload,
};
use tether_backup::create::{self, BackupInput, NoProgress, ProjectInput};
use tether_store::{Store, project_dir};
use tether_types::{ModelRef, PermissionMode, Provider};
use tether_workspace::archive::{CreateOptions, create_zip};
use zip::ZipArchive;

use super::{
    BackupOptionsView, BackupRuntime, BackupRuntimeError, apply_pending_restore,
    ensure_supported_schema,
};

struct Fixture {
    root: tempfile::TempDir,
    data: std::path::PathBuf,
    database: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().expect("fixture directory");
    let data = root.path().join("files");
    let database = root.path().join("databases/tether.db");
    let mut store = Store::open(&database).expect("database");
    let project = store.create_project("Demo", 1).expect("project");
    let workspace = project_dir(&data.join("workspaces"), &project);
    fs::create_dir_all(&workspace).expect("workspace");
    fs::write(workspace.join("main.rs"), b"fn main() {}\n").expect("project file");
    let session = store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "fixture".into(),
            },
            PermissionMode::Ask,
            2,
        )
        .expect("session");
    store.begin_turn(&session.id, "hello", 3).expect("message");
    fs::create_dir_all(data.join("memory")).expect("memory");
    fs::write(data.join("memory/MEMORY.md"), b"remember").expect("memory file");
    Fixture {
        root,
        data,
        database,
    }
}

fn options(project_ids: Option<Vec<String>>) -> BackupOptionsView {
    BackupOptionsView {
        project_ids,
        include_history: true,
        passphrase: None,
    }
}

fn artifact_files(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn collect(root: &Path, current: &Path, files: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(current).expect("artifact directory") {
            let entry = entry.expect("artifact entry");
            collect_entry(root, &entry.path(), files);
        }
    }
    fn collect_entry(root: &Path, path: &Path, files: &mut Vec<(String, Vec<u8>)>) {
        if path.is_dir() {
            collect(root, path, files);
            return;
        }
        files.push((
            path.strip_prefix(root)
                .expect("artifact path")
                .to_string_lossy()
                .into_owned(),
            fs::read(path).expect("artifact bytes"),
        ));
    }
    let mut files = Vec::new();
    collect(root, root, &mut files);
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn backup_with_project_path(source: &Fixture, path: &str, backup: &std::path::Path) {
    let project = Store::open(&source.database)
        .expect("database")
        .list_projects()
        .expect("projects")
        .remove(0);
    let work = source.root.path().join("crafted-work");
    fs::create_dir(&work).expect("work directory");
    let snapshot = work.join("tether.db");
    super::snapshot_database(&source.database, &snapshot).expect("snapshot");
    let database = Connection::open(&snapshot).expect("snapshot database");
    database
        .pragma_update(None, "ignore_check_constraints", true)
        .expect("allow crafted path");
    database
        .execute("UPDATE projects SET path = ?1", [path])
        .expect("project path");
    let zip = work.join("project.zip");
    create_zip(
        project_dir(&source.data.join("workspaces"), &project),
        &zip,
        &CreateOptions::default(),
        &|| false,
    )
    .expect("project archive");
    let input = BackupInput {
        app_version: "test".into(),
        schema_version: Store::open_in_memory()
            .expect("memory database")
            .schema_version()
            .expect("schema version"),
        created_at_ms: 1,
        database_snapshot: snapshot,
        folders: Vec::new(),
        projects: vec![ProjectInput {
            id: project.id.to_string(),
            name: project.name,
            zip,
        }],
        blobs: Vec::new(),
    };
    create::create(&input, &work, backup, None, &NoProgress).expect("crafted backup");
}

fn assert_restored_history(data: &std::path::Path, database: &std::path::Path) {
    let restored = Store::open(database).expect("restored database");
    assert_eq!(restored.list_projects().expect("projects").len(), 1);
    assert_eq!(
        restored
            .messages(
                &restored
                    .list_sessions(&restored.list_projects().expect("project")[0].id)
                    .expect("sessions")[0]
                    .id
            )
            .expect("history")
            .len(),
        1
    );
    assert!(data.join("workspaces").exists());
    assert!(data.join("restore-previous").exists());
    assert!(
        !apply_pending_restore(data.to_string_lossy().into_owned())
            .expect("second apply")
            .applied
    );
}

#[test]
fn backup_create_inspect_and_selected_restore_round_trip_history() {
    let source = fixture();
    let backup = source.root.path().join("backup.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    let created = runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    assert_eq!(created.project_count, 1);
    assert_eq!(created.session_count, 1);
    assert_eq!(created.message_count, 1);

    let preview = runtime
        .inspect_backup(backup.to_string_lossy().into_owned(), None)
        .expect("preview");
    assert_eq!(preview.projects.len(), 1);
    assert_eq!(preview.session_count, 1);
    assert_eq!(preview.message_count, 1);

    let clean = tempfile::tempdir().expect("clean directory");
    let clean_data = clean.path().join("files");
    let clean_database = clean.path().join("databases/tether.db");
    Store::open(&clean_database).expect("clean database");
    let clean_runtime = BackupRuntime::new(
        clean_data.to_str().expect("clean data path"),
        clean_database.to_str().expect("clean database path"),
    )
    .expect("clean runtime");
    clean_runtime
        .stage_restore(
            backup.to_string_lossy().into_owned(),
            None,
            Some(vec![preview.projects[0].project_id.clone()]),
        )
        .expect("stage");
    let outcome = apply_pending_restore(clean_data.to_string_lossy().into_owned()).expect("apply");
    assert!(outcome.applied);
    assert_restored_history(&clean_data, &clean_database);
}

#[test]
fn artifacts_library_survives_backup_and_restore() {
    let source = fixture();
    let artifact_bytes = {
        let mut bytes = Vec::with_capacity(25 * 1024 * 1024);
        bytes.push(b'"');
        bytes.resize(25 * 1024 * 1024 - 1, b'a');
        bytes.push(b'"');
        bytes
    };
    fs::create_dir_all(source.data.join("artifacts")).expect("artifacts folder");
    fs::write(
        source.data.join("artifacts/artifacts.json"),
        &artifact_bytes,
    )
    .expect("artifacts file");
    let backup = source.root.path().join("artifacts.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");

    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    let (_clean, data, _database) = restore_into_clean(&backup, None);

    assert_eq!(
        fs::read(data.join("artifacts/artifacts.json")).expect("restored artifacts"),
        artifact_bytes
    );
}

#[test]
fn folder_artifacts_with_history_survive_backup_byte_for_byte() {
    let source = fixture();
    let artifacts = source.data.join("artifacts");
    let store = ArtifactStore::open(&artifacts).expect("artifact store");
    let text = store
        .create_text(
            "Notes",
            TextPayload {
                format: TextFormat::Document,
                language: None,
                text: "first".into(),
            },
            None,
            None,
            "agent",
            Some("initial"),
        )
        .expect("text artifact");
    store
        .save_text(&text.id, 1, "second".into(), "you", Some("edited"))
        .expect("text history");
    store
        .create(
            ArtifactKind::Docs,
            tether_artifacts::Metadata {
                title: "Brief".into(),
                ..tether_artifacts::Metadata::default()
            },
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Paragraph {
                    text: "body".into(),
                }],
            }),
        )
        .expect("docs artifact");
    let before = artifact_files(&artifacts);
    let backup = source.root.path().join("folder-artifacts.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    let (_clean, data, _database) = restore_into_clean(&backup, None);
    assert_eq!(artifact_files(&data.join("artifacts")), before);
}

#[test]
fn backup_without_an_artifacts_folder_succeeds() {
    let source = fixture();
    let backup = source.root.path().join("without-artifacts.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");

    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    let (_clean, data, _database) = restore_into_clean(&backup, None);

    assert!(!data.join("artifacts/artifacts.json").exists());
}

#[test]
fn unsafe_database_project_paths_fail_restore_without_escaping_staging() {
    for path_kind in ["absolute", "parent", "nested parent", "empty"] {
        let source = fixture();
        let clean = tempfile::tempdir().expect("clean directory");
        let clean_data = clean.path().join("files");
        let clean_database = clean.path().join("databases/tether.db");
        Store::open(&clean_database).expect("clean database");
        let absolute = clean.path().join("escaped-absolute");
        let path = match path_kind {
            "absolute" => absolute.to_str().expect("absolute path"),
            "parent" => "../x",
            "nested parent" => "a/../../x",
            _ => "",
        };
        let outside = if path_kind == "absolute" {
            absolute.clone()
        } else {
            clean_data.join("x")
        };
        let backup = source.root.path().join("crafted.tetherbackup");
        backup_with_project_path(&source, path, &backup);
        let runtime = BackupRuntime::new(
            clean_data.to_str().expect("data path"),
            clean_database.to_str().expect("database path"),
        )
        .expect("runtime");
        assert!(
            matches!(
                runtime.stage_restore(backup.to_string_lossy().into_owned(), None, None),
                Err(BackupRuntimeError::Corrupt)
            ),
            "path {path:?} must be rejected"
        );
        assert!(!outside.exists(), "path {path:?} escaped staging");
        assert!(!clean_data.join("restore-staging").exists());
    }
}

#[test]
fn second_restore_rotates_recovery_copy_and_pending_stage_stays_busy() {
    let source = fixture();
    let backup = source.root.path().join("backup.tetherbackup");
    let source_runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    source_runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    let clean = tempfile::tempdir().expect("clean directory");
    let clean_data = clean.path().join("files");
    let clean_database = clean.path().join("databases/tether.db");
    Store::open(&clean_database).expect("clean database");
    let runtime = BackupRuntime::new(
        clean_data.to_str().expect("data path"),
        clean_database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .stage_restore(backup.to_string_lossy().into_owned(), None, None)
        .expect("first stage");
    apply_pending_restore(clean_data.to_string_lossy().into_owned()).expect("first apply");
    fs::write(
        clean_data.join("memory/before-second.md"),
        b"second recovery",
    )
    .expect("live memory");
    runtime
        .stage_restore(backup.to_string_lossy().into_owned(), None, None)
        .expect("second stage");
    assert!(matches!(
        runtime.stage_restore(backup.to_string_lossy().into_owned(), None, None),
        Err(BackupRuntimeError::Busy)
    ));
    assert!(clean_data.join("restore-previous").exists());
    apply_pending_restore(clean_data.to_string_lossy().into_owned()).expect("second apply");
    assert_eq!(
        fs::read(clean_data.join("restore-previous/memory/before-second.md"))
            .expect("new recovery copy"),
        b"second recovery"
    );
}

#[test]
fn wrong_passphrase_and_tampering_leave_live_data_untouched() {
    let fixture = fixture();
    let backup = fixture.root.path().join("encrypted.tetherbackup");
    let runtime = BackupRuntime::new(
        fixture.data.to_str().expect("data path"),
        fixture.database.to_str().expect("database path"),
    )
    .expect("runtime");
    let mut encrypted = options(None);
    encrypted.passphrase = Some("correct horse".into());
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), encrypted)
        .expect("encrypted backup");
    assert!(matches!(
        runtime.inspect_backup(backup.to_string_lossy().into_owned(), None),
        Err(BackupRuntimeError::PassphraseRequired)
    ));
    assert!(matches!(
        runtime.inspect_backup(
            backup.to_string_lossy().into_owned(),
            Some("wrong horse".into())
        ),
        Err(BackupRuntimeError::WrongPassphrase)
    ));
    assert!(!fixture.data.join("restore-staging").exists());

    let mut bytes = fs::read(&backup).expect("backup bytes");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&backup, bytes).expect("tampered backup");
    assert!(matches!(
        runtime.inspect_backup(
            backup.to_string_lossy().into_owned(),
            Some("correct horse".into())
        ),
        Err(BackupRuntimeError::Corrupt | BackupRuntimeError::WrongPassphrase)
    ));
    assert_eq!(
        Store::open(&fixture.database)
            .expect("database")
            .list_projects()
            .expect("projects")
            .len(),
        1
    );
}

#[test]
fn interrupted_apply_resumes_from_the_marker() {
    let source = fixture();
    let backup = source.root.path().join("backup.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");

    let clean = tempfile::tempdir().expect("clean directory");
    let clean_data = clean.path().join("files");
    let clean_database = clean.path().join("databases/tether.db");
    Store::open(&clean_database).expect("clean database");
    let clean_runtime = BackupRuntime::new(
        clean_data.to_str().expect("clean data path"),
        clean_database.to_str().expect("clean database path"),
    )
    .expect("clean runtime");
    clean_runtime
        .stage_restore(backup.to_string_lossy().into_owned(), None, None)
        .expect("stage");

    let live_memory = clean_data.join("memory");
    fs::create_dir_all(&live_memory).expect("live memory");
    fs::write(live_memory.join("old.md"), b"old").expect("old memory");
    let previous_memory = clean_data.join("restore-previous/memory");
    fs::create_dir_all(previous_memory.parent().expect("previous parent")).expect("previous");
    fs::rename(&live_memory, &previous_memory).expect("halfway swap");
    let marker = clean_data.join("restore-staging/marker.json");
    let marker_text = fs::read_to_string(&marker).expect("marker");
    fs::write(&marker, marker_text.replace("\"staged\"", "\"applying\"")).expect("applying marker");

    let outcome = apply_pending_restore(clean_data.to_string_lossy().into_owned()).expect("apply");
    assert!(outcome.applied);
    assert!(outcome.recovered);
    assert!(!clean_data.join("restore-staging").exists());
}

#[test]
fn cancel_staged_restore_changes_nothing_live() {
    let fixture = fixture();
    let backup = fixture.root.path().join("backup.tetherbackup");
    let runtime = BackupRuntime::new(
        fixture.data.to_str().expect("data path"),
        fixture.database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    runtime
        .stage_restore(backup.to_string_lossy().into_owned(), None, None)
        .expect("stage");
    runtime.cancel_staged_restore().expect("cancel");
    assert!(!fixture.data.join("restore-staging").exists());
    assert!(fixture.database.exists());
}

#[test]
fn selected_restore_omits_unchosen_projects_and_history_can_be_excluded() {
    let fixture = fixture();
    let second = {
        let mut store = Store::open(&fixture.database).expect("database");
        let project = store.create_project("Second", 4).expect("second project");
        let workspace = project_dir(&fixture.data.join("workspaces"), &project);
        fs::create_dir_all(&workspace).expect("second workspace");
        fs::write(workspace.join("second.txt"), b"second").expect("second file");
        project
    };
    let backup = fixture.root.path().join("selected.tetherbackup");
    let runtime = BackupRuntime::new(
        fixture.data.to_str().expect("data path"),
        fixture.database.to_str().expect("database path"),
    )
    .expect("runtime");
    let mut create_options = options(None);
    create_options.include_history = false;
    let summary = runtime
        .create_backup(backup.to_string_lossy().into_owned(), create_options)
        .expect("backup");
    assert_eq!(summary.project_count, 2);
    assert_eq!(summary.session_count, 0);
    let clean = tempfile::tempdir().expect("clean directory");
    let clean_data = clean.path().join("files");
    let clean_database = clean.path().join("databases/tether.db");
    Store::open(&clean_database).expect("clean database");
    let clean_runtime = BackupRuntime::new(
        clean_data.to_str().expect("clean data"),
        clean_database.to_str().expect("clean database"),
    )
    .expect("clean runtime");
    clean_runtime
        .stage_restore(
            backup.to_string_lossy().into_owned(),
            None,
            Some(vec![second.id.to_string()]),
        )
        .expect("clean stage");
    apply_pending_restore(clean_data.to_string_lossy().into_owned()).expect("apply");
    let restored = Store::open(&clean_database).expect("restored database");
    assert_eq!(restored.list_projects().expect("projects").len(), 1);
    assert_eq!(
        restored.list_sessions(&second.id).expect("sessions").len(),
        0
    );
}

#[test]
fn preview_lists_missing_keys_and_plain_backup_has_no_key_material() {
    let fixture = fixture();
    let connection = Connection::open(&fixture.database).expect("database");
    connection
        .execute(
            "INSERT INTO provider_configs (provider, secret_ref, status) VALUES ('openai', 'provider-openai', 'unset')",
            [],
        )
        .expect("provider reference");
    connection
        .execute(
            "INSERT INTO github_token_info (id, kind, scopes_json, login, can_read_repos, checked_at) VALUES (1, 'classic', '[]', 'fixture', 1, 1)",
            [],
        )
        .expect("github reference");
    fs::create_dir_all(fixture.data.join("secrets")).expect("secret folder");
    fs::write(
        fixture.data.join("secrets/provider-openai.bin"),
        b"planted-secret-value",
    )
    .expect("planted secret");
    let backup = fixture.root.path().join("plain.tetherbackup");
    let runtime = BackupRuntime::new(
        fixture.data.to_str().expect("data path"),
        fixture.database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    let preview = runtime
        .inspect_backup(backup.to_string_lossy().into_owned(), None)
        .expect("preview");
    assert_eq!(
        preview.missing_keys,
        vec!["github-oauth".to_owned(), "provider-openai".to_owned()]
    );
    let mut archive = ZipArchive::new(File::open(&backup).expect("zip")).expect("archive");
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("entry");
        let name = entry.name().expect("entry name").into_owned();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut bytes).expect("entry bytes");
        assert!(!name.contains("secret"));
        assert!(
            !bytes
                .windows(b"planted-secret-value".len())
                .any(|window| { window == b"planted-secret-value" })
        );
    }
}

#[test]
fn newer_schema_is_rejected_before_restore_staging() {
    let supported = Store::open_in_memory()
        .expect("memory database")
        .schema_version()
        .expect("schema version");

    assert!(matches!(
        ensure_supported_schema(supported + 1),
        Err(BackupRuntimeError::UnsupportedSchema { found, .. }) if found == supported + 1
    ));
}

/// Adds one chat with a message and a file in its chat folder, and returns its id and folder.
fn add_chat(fixture: &Fixture) -> (String, std::path::PathBuf) {
    let mut store = Store::open(&fixture.database).expect("database");
    let chat = store
        .create_chat_session(
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "fixture".into(),
            },
            PermissionMode::Ask,
            4,
        )
        .expect("chat");
    store
        .begin_turn(&chat.id, "chat hello", 5)
        .expect("chat message");
    let workspace = store.chat_workspace(4).expect("chat workspace");
    let folder = project_dir(&fixture.data.join("workspaces"), &workspace).join(chat.id.as_str());
    fs::create_dir_all(&folder).expect("chat folder");
    fs::write(folder.join("draft.md"), b"chat draft").expect("chat file");
    (chat.id.to_string(), folder)
}

/// Creates a backup of the fixture, then restores it into a new clean folder with `selection`.
fn restore_into_clean(
    backup: &std::path::Path,
    selection: Option<Vec<String>>,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let clean = tempfile::tempdir().expect("clean directory");
    let data = clean.path().join("files");
    let database = clean.path().join("databases/tether.db");
    Store::open(&database).expect("clean database");
    let runtime = BackupRuntime::new(
        data.to_str().expect("clean data"),
        database.to_str().expect("clean database"),
    )
    .expect("clean runtime");
    runtime
        .stage_restore(backup.to_string_lossy().into_owned(), None, selection)
        .expect("stage");
    apply_pending_restore(data.to_string_lossy().into_owned()).expect("apply");
    (clean, data, database)
}

fn assert_chat_survives(data: &std::path::Path, database: &std::path::Path, chat_id: &str) {
    let restored = Store::open(database).expect("restored database");
    let chats = restored.list_chat_sessions().expect("chats");
    assert_eq!(
        chats
            .iter()
            .map(|chat| chat.id.as_str())
            .collect::<Vec<_>>(),
        [chat_id]
    );
    assert_eq!(
        restored.messages(&chats[0].id).expect("chat history").len(),
        1
    );
    let file = data.join("workspaces/chats").join(chat_id).join("draft.md");
    assert_eq!(fs::read(file).expect("chat file"), b"chat draft");
}

#[test]
fn chat_folder_and_history_survive_backup_and_restore_with_any_selection() {
    let source = fixture();
    let (chat_id, _folder) = add_chat(&source);
    let backup = source.root.path().join("chats.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    let summary = runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    assert_eq!(
        summary.project_count, 1,
        "the chat workspace is not a project"
    );
    assert_eq!(summary.session_count, 2);

    let preview = runtime
        .inspect_backup(backup.to_string_lossy().into_owned(), None)
        .expect("preview");
    assert_eq!(
        preview.projects.len(),
        1,
        "the chat workspace is not listed"
    );

    let (_empty, empty_data, empty_database) = restore_into_clean(&backup, Some(Vec::new()));
    assert_chat_survives(&empty_data, &empty_database, &chat_id);
    assert_eq!(
        Store::open(&empty_database)
            .expect("restored")
            .list_projects()
            .expect("projects")
            .len(),
        0
    );

    let project_id = preview.projects[0].project_id.clone();
    let (_chosen, chosen_data, chosen_database) =
        restore_into_clean(&backup, Some(vec![project_id.clone()]));
    assert_chat_survives(&chosen_data, &chosen_database, &chat_id);
    assert_eq!(
        Store::open(&chosen_database)
            .expect("restored")
            .list_projects()
            .expect("projects")
            .iter()
            .map(|project| project.id.to_string())
            .collect::<Vec<_>>(),
        [project_id]
    );
}

#[test]
fn backup_without_history_carries_no_chat_and_restores_none() {
    let source = fixture();
    let _chat = add_chat(&source);
    let backup = source.root.path().join("no-history.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    let mut no_history = options(None);
    no_history.include_history = false;
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), no_history)
        .expect("backup");
    let (_clean, data, database) = restore_into_clean(&backup, None);
    let restored = Store::open(&database).expect("restored database");
    assert_eq!(restored.list_chat_sessions().expect("chats").len(), 0);
    assert!(!data.join("workspaces/chats").exists());
}

#[test]
fn chat_workspace_without_a_folder_still_backs_up() {
    let source = fixture();
    Store::open(&source.database)
        .expect("database")
        .chat_workspace(4)
        .expect("chat workspace");
    let backup = source.root.path().join("empty-chat.tetherbackup");
    let runtime = BackupRuntime::new(
        source.data.to_str().expect("data path"),
        source.database.to_str().expect("database path"),
    )
    .expect("runtime");
    runtime
        .create_backup(backup.to_string_lossy().into_owned(), options(None))
        .expect("backup");
    restore_into_clean(&backup, None);
}
