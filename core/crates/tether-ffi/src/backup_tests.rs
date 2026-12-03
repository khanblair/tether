use std::fs::{self, File};

use rusqlite::Connection;
use tether_store::{Store, project_dir};
use tether_types::{ModelRef, PermissionMode, Provider};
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
