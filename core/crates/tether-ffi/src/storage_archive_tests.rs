use std::fmt::Write as FmtWrite;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use tether_store::{ProjectRecord, Store, project_dir};
use tether_types::{ModelRef, PermissionMode, Provider, SessionStatus};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::{ArchiveVerifyView, StorageError, StorageRuntime};

struct Fixture {
    root: tempfile::TempDir,
    database: PathBuf,
    workspaces: PathBuf,
    runtime: Arc<StorageRuntime>,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("db").join("tether.db");
    let workspaces = root.path().join("workspaces");
    fs::create_dir_all(&workspaces).unwrap();
    let runtime = StorageRuntime::new(
        database.to_str().unwrap(),
        root.path().join("files").to_str().unwrap(),
        workspaces.to_str().unwrap(),
    )
    .unwrap();
    Fixture {
        root,
        database,
        workspaces,
        runtime,
    }
}

fn project(fixture: &Fixture, name: &str, root: Option<&Path>) -> ProjectRecord {
    let mut store = Store::open(&fixture.database).unwrap();
    if let Some(root) = root {
        store.set_new_project_root(root.to_str()).unwrap();
    }
    let project = store.create_project(name, 1).unwrap();
    if root.is_some() {
        store.set_new_project_root(None).unwrap();
    }
    fs::create_dir_all(project_dir(&fixture.workspaces, &project)).unwrap();
    project
}

fn folder(fixture: &Fixture, project: &ProjectRecord) -> PathBuf {
    project_dir(&fixture.workspaces, project)
}

fn reload(fixture: &Fixture, project: &ProjectRecord) -> ProjectRecord {
    Store::open(&fixture.database)
        .unwrap()
        .load_project(&project.id)
        .unwrap()
        .unwrap()
}

fn export(fixture: &Fixture, project: &ProjectRecord, ignored: bool) -> PathBuf {
    let zip = fixture.root.path().join(format!("{}.zip", project.id));
    let runtime = super::ProjectRuntime::new(
        fixture.database.to_str().unwrap(),
        fixture.workspaces.to_str().unwrap(),
    )
    .unwrap();
    runtime
        .export_project_zip(
            project.id.to_string(),
            zip.to_str().unwrap().into(),
            ignored,
        )
        .unwrap();
    zip
}

fn hash(path: &Path) -> String {
    let mut input = File::open(path).unwrap();
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let read = input.read(&mut buffer).unwrap();
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    hex(digest.finalize().as_slice())
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        if write!(output, "{byte:02x}").is_err() {
            break;
        }
    }
    output
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).unwrap();
    let mut zip = ZipWriter::new(file);
    for (name, bytes) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn archive(fixture: &Fixture, project: &ProjectRecord, zip: &Path) {
    fixture
        .runtime
        .archive_project_files(
            project.id.to_string(),
            zip.to_str().unwrap().into(),
            "saved.zip".into(),
            true,
            200,
        )
        .unwrap();
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "The assertion consumes the result to match its error"
)]
fn assert_mismatch(result: Result<ArchiveVerifyView, StorageError>) {
    assert!(matches!(result, Err(StorageError::ArchiveMismatch { .. })));
}

#[test]
fn verify_matches_an_export_and_hashes_the_zip_independently() {
    let fixture = fixture();
    let project = project(&fixture, "Verify", None);
    fs::write(folder(&fixture, &project).join("main.txt"), b"hello").unwrap();
    let zip = export(&fixture, &project, true);
    let view = fixture
        .runtime
        .verify_project_archive(project.id.to_string(), zip.to_str().unwrap().into(), true)
        .unwrap();
    assert_eq!(view.files, 1);
    assert_eq!(view.bytes, 5);
    assert_eq!(view.sha256, hash(&zip));
    assert!(view.not_archived.is_empty());
}

#[test]
fn verify_rejects_changed_and_missing_files() {
    let fixture = fixture();
    let project = project(&fixture, "Verify", None);
    let root = folder(&fixture, &project);
    fs::write(root.join("a.txt"), b"one").unwrap();
    fs::write(root.join("b.txt"), b"two").unwrap();
    let zip = export(&fixture, &project, true);
    fs::write(root.join("a.txt"), b"won").unwrap();
    assert_mismatch(fixture.runtime.verify_project_archive(
        project.id.to_string(),
        zip.to_str().unwrap().into(),
        true,
    ));
    write_zip(&zip, &[("a.txt", b"won")]);
    assert_mismatch(fixture.runtime.verify_project_archive(
        project.id.to_string(),
        zip.to_str().unwrap().into(),
        true,
    ));
}

#[test]
fn verify_reports_ignored_top_level_entries() {
    let fixture = fixture();
    let project = project(&fixture, "Ignored", None);
    let root = folder(&fixture, &project);
    fs::write(root.join(".gitignore"), ".env\n").unwrap();
    fs::write(root.join(".env"), b"secret").unwrap();
    fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
    fs::write(root.join("node_modules/pkg/index.js"), b"moduledata").unwrap();
    let zip = export(&fixture, &project, false);
    let view = fixture
        .runtime
        .verify_project_archive(project.id.to_string(), zip.to_str().unwrap().into(), false)
        .unwrap();
    let paths: Vec<_> = view
        .not_archived
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert_eq!(paths, vec!["node_modules", ".env"]);
    let zip = export(&fixture, &project, true);
    let view = fixture
        .runtime
        .verify_project_archive(project.id.to_string(), zip.to_str().unwrap().into(), true)
        .unwrap();
    assert!(view.not_archived.is_empty());
}

#[test]
fn archive_moves_files_marks_project_and_reports_storage_metadata() {
    let fixture = fixture();
    let project = project(&fixture, "Archive", None);
    let root = folder(&fixture, &project);
    fs::write(root.join("file.txt"), b"archive me").unwrap();
    let zip = export(&fixture, &project, true);
    let bytes = fs::metadata(root.join("file.txt")).unwrap().len();
    let report = fixture
        .runtime
        .archive_project_files(
            project.id.to_string(),
            zip.to_str().unwrap().into(),
            "saved.zip".into(),
            true,
            200,
        )
        .unwrap();
    assert_eq!(report.bytes_freed, bytes);
    assert!(root.is_dir());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    let stored = reload(&fixture, &project);
    assert_eq!(stored.archive.as_ref().unwrap().name, "saved.zip");
    let view = fixture.runtime.project_storage().unwrap().remove(0);
    assert_eq!(view.archived_name.as_deref(), Some("saved.zip"));
    assert_eq!(view.archived_bytes, fs::metadata(&zip).unwrap().len());
    assert!(matches!(
        fixture.runtime.archive_project_files(
            project.id.to_string(),
            zip.to_str().unwrap().into(),
            "saved.zip".into(),
            true,
            201
        ),
        Err(StorageError::AlreadyArchived)
    ));
}

#[test]
fn archive_refuses_when_a_file_changed_after_the_export() {
    let fixture = fixture();
    let project = project(&fixture, "Changed", None);
    let root = folder(&fixture, &project);
    fs::write(root.join("a.txt"), b"one").unwrap();
    let zip = export(&fixture, &project, true);
    fs::write(root.join("a.txt"), b"won").unwrap();
    let result = fixture.runtime.archive_project_files(
        project.id.to_string(),
        zip.to_str().unwrap().into(),
        "saved.zip".into(),
        true,
        200,
    );
    assert!(matches!(result, Err(StorageError::ArchiveMismatch { .. })));
    assert_eq!(fs::read(root.join("a.txt")).unwrap(), b"won");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    assert!(reload(&fixture, &project).archive.is_none());
}

#[test]
fn archive_uses_the_verified_hash_not_a_caller_value() {
    let fixture = fixture();
    let project = project(&fixture, "Hash", None);
    fs::write(folder(&fixture, &project).join("a.txt"), b"hello").unwrap();
    let zip = export(&fixture, &project, true);
    archive(&fixture, &project, &zip);
    let saved = reload(&fixture, &project).archive.unwrap();
    assert_eq!(saved.sha256, Some(hash(&zip)));
    assert_eq!(saved.bytes, fs::metadata(&zip).unwrap().len());
}

#[test]
fn verification_does_not_use_the_system_temp_folder() {
    let fixture = fixture();
    let project = project(&fixture, "Temp", None);
    fs::write(folder(&fixture, &project).join("a.txt"), b"hello").unwrap();
    let zip = export(&fixture, &project, true);
    let view = fixture
        .runtime
        .verify_project_archive(project.id.to_string(), zip.to_str().unwrap().into(), true)
        .unwrap();
    assert_eq!(view.files, 1);
    let work = fixture.root.path().join("files").join(".tmp-verify");
    assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    for source in [
        include_str!("storage_archive.rs"),
        include_str!("storage_archive_verify.rs"),
    ] {
        assert!(!source.contains("temp_dir"));
    }
}

#[test]
fn verify_of_three_thousand_files_is_not_quadratic() {
    let fixture = fixture();
    let project = project(&fixture, "Many", None);
    let root = folder(&fixture, &project);
    for index in 0..3_000 {
        fs::write(root.join(format!("file-{index:05}.txt")), b"x").unwrap();
    }
    let zip = export(&fixture, &project, true);
    let started = Instant::now();
    let view = fixture
        .runtime
        .verify_project_archive(project.id.to_string(), zip.to_str().unwrap().into(), true)
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(view.files, 3_000);
    assert!(
        elapsed < Duration::from_secs(20),
        "verification took {elapsed:?}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "This test keeps the three archive refusal paths together"
)]
fn archive_refuses_busy_external_and_failed_database_mark_without_touching_files() {
    let fixture = fixture();
    let busy = project(&fixture, "Busy", None);
    let mut store = Store::open(&fixture.database).unwrap();
    let session = store
        .create_session(
            &busy.id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "test".into(),
            },
            PermissionMode::Ask,
            1,
        )
        .unwrap();
    store
        .set_session_status(&session.id, SessionStatus::Streaming, 2)
        .unwrap();
    let busy_root = folder(&fixture, &busy);
    fs::write(busy_root.join("keep"), b"keep").unwrap();
    assert!(matches!(
        fixture.runtime.archive_project_files(
            busy.id.to_string(),
            "missing.zip".into(),
            "busy.zip".into(),
            true,
            2
        ),
        Err(StorageError::Busy)
    ));
    assert!(busy_root.join("keep").exists());

    let external_root = fixture.root.path().join("external");
    fs::create_dir_all(&external_root).unwrap();
    let external = project(&fixture, "External", Some(&external_root));
    let external_folder = project_dir(&fixture.workspaces, &external);
    fs::write(external_folder.join("keep"), b"keep").unwrap();
    assert!(matches!(
        fixture.runtime.archive_project_files(
            external.id.to_string(),
            "missing.zip".into(),
            "external.zip".into(),
            true,
            2
        ),
        Err(StorageError::InvalidPath)
    ));
    assert!(external_folder.join("keep").exists());

    let rollback = project(&fixture, "Rollback", None);
    let rollback_folder = folder(&fixture, &rollback);
    fs::write(rollback_folder.join("keep"), b"keep").unwrap();
    let zip = export(&fixture, &rollback, true);
    Connection::open(&fixture.database)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_archive BEFORE UPDATE OF archive_name ON projects
             BEGIN SELECT RAISE(ABORT, 'archive failure'); END;",
        )
        .unwrap();
    assert!(matches!(
        fixture.runtime.archive_project_files(
            rollback.id.to_string(),
            zip.to_str().unwrap().into(),
            "rollback.zip".into(),
            true,
            2
        ),
        Err(StorageError::Unavailable)
    ));
    assert!(rollback_folder.join("keep").exists());
    assert_eq!(fs::read_dir(&rollback_folder).unwrap().count(), 1);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "This test covers the restore round trip and its two guards"
)]
fn restore_round_trips_and_refuses_wrong_or_non_empty_inputs() {
    let fixture = fixture();
    let project = project(&fixture, "Restore", None);
    let root = folder(&fixture, &project);
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("nested/file"), b"bytes").unwrap();
    let zip = export(&fixture, &project, true);
    archive(&fixture, &project, &zip);
    assert!(matches!(
        fixture.runtime.restore_project_archive(
            project.id.to_string(),
            fixture
                .root
                .path()
                .join("other.zip")
                .to_str()
                .unwrap()
                .into()
        ),
        Err(StorageError::Io { .. })
    ));
    assert!(matches!(
        fixture
            .runtime
            .restore_project_archive(project.id.to_string(), zip.to_str().unwrap().into()),
        Ok(report) if report.files == 1 && report.bytes == 5
    ));
    assert_eq!(fs::read(root.join("nested/file")).unwrap(), b"bytes");
    assert!(reload(&fixture, &project).archive.is_none());

    let zip = export(&fixture, &project, true);
    archive(&fixture, &project, &zip);
    fs::write(&zip, b"different").unwrap();
    assert!(matches!(
        fixture
            .runtime
            .restore_project_archive(project.id.to_string(), zip.to_str().unwrap().into()),
        Err(StorageError::ArchiveMismatch { detail })
            if detail == "this is not the archive that was saved"
    ));
    fs::write(root.join("unexpected"), b"keep").unwrap();
    let saved_zip = fixture.root.path().join("saved.zip");
    write_zip(&saved_zip, &[("nested/file", b"bytes")]);
    let saved_hash = hash(&saved_zip);
    let mut store = Store::open(&fixture.database).unwrap();
    store
        .mark_project_archived(&project.id, 1, "saved.zip", &saved_hash, 5)
        .unwrap();
    assert!(matches!(
        fixture
            .runtime
            .restore_project_archive(project.id.to_string(), saved_zip.to_str().unwrap().into()),
        Err(StorageError::InvalidPath)
    ));
}

#[test]
fn restore_failed_extraction_leaves_archive_and_no_staging_folder() {
    let fixture = fixture();
    let project = project(&fixture, "Escape", None);
    let root = folder(&fixture, &project);
    let zip = fixture.root.path().join("escape.zip");
    write_zip(&zip, &[("../escape", b"bad")]);
    let zip_hash = hash(&zip);
    Store::open(&fixture.database)
        .unwrap()
        .mark_project_archived(
            &project.id,
            1,
            "escape.zip",
            &zip_hash,
            fs::metadata(&zip).unwrap().len(),
        )
        .unwrap();
    let result = fixture
        .runtime
        .restore_project_archive(project.id.to_string(), zip.to_str().unwrap().into());
    assert!(matches!(result, Err(StorageError::InvalidPath)));
    assert!(root.is_dir());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    assert!(
        !fixture
            .workspaces
            .join(format!(".restore-{}", project.id))
            .exists()
    );
    assert!(reload(&fixture, &project).archive.is_some());
}

#[test]
fn restore_refuses_a_project_that_is_not_archived() {
    let fixture = fixture();
    let project = project(&fixture, "Plain", None);
    assert!(matches!(
        fixture
            .runtime
            .restore_project_archive(project.id.to_string(), "missing.zip".into()),
        Err(StorageError::NotArchived)
    ));
}
