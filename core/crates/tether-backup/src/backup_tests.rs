use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::BackupError;
use crate::create::{BackupInput, BlobInput, FolderInput, NoProgress, Progress, ProjectInput};
use crate::crypt::{KdfParams, is_encrypted};
use crate::manifest::{BackupFile, BackupManifest, FORMAT, MANIFEST_PATH};
use crate::read::{extract, inspect, verify};

fn cheap_params() -> KdfParams {
    KdfParams {
        memory_kib: 8,
        iterations: 1,
        parallelism: 1,
    }
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("fixture parent is created");
    }
    fs::write(path, bytes).expect("fixture is written");
}

fn input(root: &Path) -> BackupInput {
    BackupInput {
        app_version: "0.0.1".to_owned(),
        schema_version: 7,
        created_at_ms: 1_735_689_600_000,
        database_snapshot: root.join("snapshot.db"),
        folders: vec![
            FolderInput {
                zip_prefix: "memory".to_owned(),
                path: root.join("memory"),
                skip_top_level: Vec::new(),
            },
            FolderInput {
                zip_prefix: "skills".to_owned(),
                path: root.join("skills"),
                skip_top_level: vec![".quarantine".to_owned()],
            },
            FolderInput {
                zip_prefix: "artifacts".to_owned(),
                path: root.join("artifacts"),
                skip_top_level: Vec::new(),
            },
        ],
        projects: vec![ProjectInput {
            id: "demo".to_owned(),
            name: "Demo".to_owned(),
            zip: root.join("demo.zip"),
        }],
        blobs: vec![BlobInput {
            hash: "ab".to_owned() + &"c".repeat(62),
            path: root.join("blob"),
        }],
    }
}

fn fixture() -> (TempDir, BackupInput) {
    let temp = tempfile::tempdir().expect("fixture directory is created");
    write_file(&temp.path().join("snapshot.db"), b"database");
    write_file(&temp.path().join("memory/MEMORY.md"), b"memory");
    write_file(&temp.path().join("memory/nested/note.md"), b"note");
    write_file(&temp.path().join("skills/SKILL.md"), b"skill");
    write_file(&temp.path().join("skills/.quarantine/hidden"), b"hidden");
    write_file(
        &temp.path().join("artifacts/artifacts.json"),
        b"{\"version\":1}",
    );
    write_file(&temp.path().join("demo.zip"), b"project archive");
    write_file(&temp.path().join("blob"), b"checkpoint");
    let input = input(temp.path());
    (temp, input)
}

fn create_backup(temp: &TempDir, input: &BackupInput, passphrase: Option<&str>) -> PathBuf {
    let work = temp.path().join("work");
    let dest = temp.path().join("backup.tetherbackup");
    fs::create_dir(&work).expect("work directory is created");
    crate::create::create_with_params(input, &work, &dest, passphrase, &NoProgress, cheap_params())
        .expect("backup is created");
    dest
}

fn rewrite_backup(
    source: &Path,
    destination: &Path,
    omit: Option<&str>,
    add_extra: bool,
    edit_manifest: Option<fn(&mut BackupManifest)>,
) {
    let mut archive = zip::ZipArchive::new(File::open(source).expect("source zip opens"))
        .expect("source zip is valid");
    let mut writer = ZipWriter::new(File::create(destination).expect("destination zip opens"));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("source entry opens");
        let name = entry
            .name()
            .expect("source entry name is UTF-8")
            .into_owned();
        if omit == Some(name.as_str()) {
            continue;
        }
        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .expect("source entry reads");
        if name == MANIFEST_PATH {
            contents = edited_manifest(&contents, edit_manifest);
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .expect("rewritten entry starts");
        writer.write_all(&contents).expect("rewritten entry writes");
    }
    if add_extra {
        writer
            .start_file("memory/unlisted.txt", SimpleFileOptions::default())
            .expect("extra entry starts");
        writer.write_all(b"extra").expect("extra entry writes");
    }
    writer.finish().expect("rewritten zip finishes");
}

fn edited_manifest(contents: &[u8], edit: Option<fn(&mut BackupManifest)>) -> Vec<u8> {
    let mut manifest: BackupManifest =
        serde_json::from_slice(contents).expect("source manifest parses");
    if let Some(edit) = edit {
        edit(&mut manifest);
    }
    serde_json::to_vec(&manifest).expect("edited manifest serializes")
}

fn lower_memory_size(manifest: &mut BackupManifest) {
    let file = manifest
        .files
        .iter_mut()
        .find(|file| file.path == "memory/MEMORY.md")
        .expect("memory manifest entry exists");
    file.bytes -= 1;
}

fn change_memory_hash(manifest: &mut BackupManifest) {
    let file = manifest
        .files
        .iter_mut()
        .find(|file| file.path == "memory/MEMORY.md")
        .expect("memory manifest entry exists");
    file.sha256 = "0".repeat(64);
}

fn exceed_extraction_cap(manifest: &mut BackupManifest) {
    manifest.files[0].bytes = crate::read_copy::MAX_EXTRACTED_BYTES + 1;
}

#[test]
fn creates_and_verifies_plain_backup_with_manifest_hashes() {
    let (temp, input) = fixture();
    let dest = create_backup(&temp, &input, None);

    let summary = verify(&dest, &temp.path().join("work"), None).expect("backup verifies");
    let paths: Vec<_> = summary
        .manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();

    assert_eq!(
        paths,
        vec![
            "db/tether.db",
            "memory/MEMORY.md",
            "memory/nested/note.md",
            "skills/SKILL.md",
            "artifacts/artifacts.json",
            "projects/demo.zip",
            &format!("blobs/ab/{}", input.blobs[0].hash),
        ]
    );
    assert!(summary.manifest.includes_checkpoints);
    assert_eq!(summary.manifest.projects[0].name, "Demo");
    assert_eq!(summary.manifest.projects[0].bytes, 15);
    assert_eq!(summary.manifest.projects[0].sha256.len(), 64);
    assert_eq!(
        summary
            .manifest
            .files
            .iter()
            .find(|file| file.path.starts_with("blobs/"))
            .expect("blob entry exists")
            .bytes,
        10
    );
    assert!(!summary.encrypted);
    assert_eq!(
        fs::read_dir(temp.path().join("work"))
            .expect("work exists")
            .count(),
        0
    );
}

#[test]
fn encrypted_backup_requires_and_checks_passphrase() {
    let (temp, input) = fixture();
    let dest = create_backup(&temp, &input, Some("correct horse"));
    let work = temp.path().join("work");

    assert!(is_encrypted(&fs::read(&dest).expect("backup is readable")));
    assert!(zip::ZipArchive::new(File::open(&dest).expect("backup opens")).is_err());
    assert!(matches!(
        inspect(&dest, &work, None),
        Err(BackupError::PassphraseRequired)
    ));
    assert!(matches!(
        inspect(&dest, &work, Some("wrong horse")),
        Err(BackupError::WrongPassphrase)
    ));
    assert!(inspect(&dest, &work, Some("correct horse")).is_ok());
    assert_eq!(fs::read_dir(work).expect("work exists").count(), 0);
}

#[test]
fn extracts_all_files_and_can_select_projects() {
    let (temp, mut input) = fixture();
    write_file(&temp.path().join("other.zip"), b"other project");
    input.projects.push(ProjectInput {
        id: "other".to_owned(),
        name: "Other".to_owned(),
        zip: temp.path().join("other.zip"),
    });
    let dest = create_backup(&temp, &input, None);
    let output = temp.path().join("output");

    extract(
        &dest,
        &temp.path().join("work"),
        None,
        &output,
        Some(&["demo".to_owned()]),
    )
    .expect("selected project extracts");

    assert_eq!(
        fs::read(output.join("db/tether.db")).expect("database extracts"),
        b"database"
    );
    assert_eq!(
        fs::read(output.join("memory/nested/note.md")).expect("nested file extracts"),
        b"note"
    );
    assert_eq!(
        fs::read(output.join("skills/SKILL.md")).expect("skill extracts"),
        b"skill"
    );
    assert_eq!(
        fs::read(output.join("artifacts/artifacts.json")).expect("artifacts extract"),
        b"{\"version\":1}"
    );
    assert_eq!(
        fs::read(output.join("projects/demo.zip")).expect("project extracts"),
        b"project archive"
    );
    assert!(output.join("projects/demo.zip").is_file());
    assert!(!output.join("projects/other.zip").exists());
}

#[test]
fn rejects_tampered_missing_and_unlisted_entries() {
    let (temp, input) = fixture();
    let dest = create_backup(&temp, &input, None);
    let bytes = fs::read(&dest).expect("backup is readable");
    let mut archive =
        zip::ZipArchive::new(File::open(&dest).expect("backup opens")).expect("zip opens");
    let index = (0..archive.len())
        .find(|index| {
            archive
                .by_index(*index)
                .expect("entry opens")
                .name()
                .expect("entry name is UTF-8")
                == "memory/MEMORY.md"
        })
        .expect("memory entry exists");
    let entry = archive.by_index(index).expect("entry opens");
    let entry_start = usize::try_from(entry.data_start().expect("entry has data"))
        .expect("test platform can index the zip file");
    drop(entry);
    drop(archive);
    let mut tampered = bytes;
    tampered[entry_start] ^= 1;
    fs::write(&dest, tampered).expect("tampered backup is written");
    assert!(verify(&dest, &temp.path().join("work"), None).is_err());
}

#[test]
fn verify_rejects_unlisted_and_missing_entries() {
    let (temp, input) = fixture();
    let original = create_backup(&temp, &input, None);
    let unlisted = temp.path().join("unlisted.zip");
    rewrite_backup(&original, &unlisted, None, true, None);
    assert!(verify(&unlisted, &temp.path().join("work"), None).is_err());

    let missing = temp.path().join("missing.zip");
    rewrite_backup(&original, &missing, Some("memory/MEMORY.md"), false, None);
    assert!(verify(&missing, &temp.path().join("work"), None).is_err());
}

#[test]
fn refuses_existing_destination_and_destination_inside_folder() {
    let (temp, input) = fixture();
    let work = temp.path().join("work");
    fs::create_dir(&work).expect("work directory is created");
    let existing = temp.path().join("existing");
    write_file(&existing, b"keep");
    assert!(matches!(
        crate::create::create(&input, &work, &existing, None, &NoProgress),
        Err(BackupError::Io { .. })
    ));

    let inside = input.folders[0].path.join("backup.tetherbackup");
    assert!(matches!(
        crate::create::create(&input, &work, &inside, None, &NoProgress),
        Err(BackupError::Io { .. })
    ));
}

struct CancelAfterFirst {
    cancelled: AtomicBool,
}

impl Progress for CancelAfterFirst {
    fn update(&self, _done_bytes: u64, _total_bytes: u64) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[test]
fn cancellation_removes_work_and_destination() {
    let (temp, input) = fixture();
    let work = temp.path().join("work");
    let dest = temp.path().join("cancelled.tetherbackup");
    fs::create_dir(&work).expect("work directory is created");
    let progress = CancelAfterFirst {
        cancelled: AtomicBool::new(false),
    };

    assert!(matches!(
        crate::create::create(&input, &work, &dest, None, &progress),
        Err(BackupError::Cancelled)
    ));
    assert!(!dest.exists());
    assert_eq!(fs::read_dir(work).expect("work exists").count(), 0);
}

#[cfg(unix)]
#[test]
fn skips_symlinks_without_copying_the_target() {
    use std::os::unix::fs::symlink;

    let (temp, input) = fixture();
    write_file(&temp.path().join("outside"), b"outside");
    symlink(temp.path().join("outside"), temp.path().join("memory/link"))
        .expect("symlink is created");
    let work = temp.path().join("work");
    let dest = temp.path().join("backup.tetherbackup");
    fs::create_dir(&work).expect("work directory is created");
    let report =
        crate::create::create_with_params(&input, &work, &dest, None, &NoProgress, cheap_params())
            .expect("backup is created");
    let summary = inspect(&dest, &work, None).expect("backup inspects");

    assert_eq!(summary.manifest.files.len(), 7);
    assert_eq!(report.skipped_links, 1);
    assert!(
        !summary
            .manifest
            .files
            .iter()
            .any(|file| file.path.contains("link") || file.path.contains("outside"))
    );
}

#[test]
fn extracts_without_overwriting_and_deletes_hash_mismatch_partial_file() {
    let (temp, input) = fixture();
    let dest = create_backup(&temp, &input, None);
    let output = temp.path().join("output");
    write_file(&output.join("memory/MEMORY.md"), b"existing");
    assert!(extract(&dest, &temp.path().join("work"), None, &output, None).is_err());
    assert_eq!(
        fs::read(output.join("memory/MEMORY.md")).expect("existing file remains"),
        b"existing"
    );

    let mismatch = temp.path().join("mismatch.zip");
    rewrite_backup(&dest, &mismatch, None, false, Some(change_memory_hash));
    let mismatch_output = temp.path().join("mismatch-output");
    assert!(
        extract(
            &mismatch,
            &temp.path().join("work"),
            None,
            &mismatch_output,
            None
        )
        .is_err()
    );
    assert!(!mismatch_output.join("memory/MEMORY.md").exists());
}

#[test]
fn refuses_entry_that_holds_more_than_declared() {
    let (temp, input) = fixture();
    let original = create_backup(&temp, &input, None);
    let smaller = temp.path().join("smaller.zip");
    rewrite_backup(&original, &smaller, None, false, Some(lower_memory_size));
    let output = temp.path().join("smaller-output");

    assert!(extract(&smaller, &temp.path().join("work"), None, &output, None).is_err());
    assert!(!output.join("memory/MEMORY.md").exists());
    assert_eq!(fs::read_dir(output.join("memory")).unwrap().count(), 0);
}

#[test]
fn refuses_manifest_over_extraction_cap_before_writing() {
    let (temp, input) = fixture();
    let original = create_backup(&temp, &input, None);
    let oversized = temp.path().join("oversized.zip");
    rewrite_backup(
        &original,
        &oversized,
        None,
        false,
        Some(exceed_extraction_cap),
    );
    let output = temp.path().join("oversized-output");

    assert!(matches!(
        extract(&oversized, &temp.path().join("work"), None, &output, None),
        Err(BackupError::Corrupt)
    ));
    assert!(!output.exists());
}

#[test]
fn rejects_manifest_path_traversal_before_writing() {
    let (temp, _) = fixture();
    let dest = temp.path().join("bad.zip");
    let manifest = BackupManifest {
        format: FORMAT,
        app_version: "0.0.1".to_owned(),
        schema_version: 1,
        created_at_ms: 1,
        includes_checkpoints: false,
        files: vec![BackupFile {
            path: "memory/../x".to_owned(),
            bytes: 1,
            sha256: "a".repeat(64),
        }],
        projects: Vec::new(),
    };
    let mut writer = ZipWriter::new(File::create(&dest).expect("bad zip opens"));
    writer
        .start_file(MANIFEST_PATH, SimpleFileOptions::default())
        .expect("manifest entry starts");
    writer
        .write_all(
            serde_json::to_string(&manifest)
                .expect("manifest serializes")
                .as_bytes(),
        )
        .expect("manifest writes");
    writer.finish().expect("bad zip finishes");

    let output = temp.path().join("output");
    assert!(matches!(
        extract(&dest, &temp.path().join("work"), None, &output, None),
        Err(BackupError::InvalidManifest { .. })
    ));
    assert!(!output.exists());
}

#[test]
fn work_files_are_removed_after_failed_read() {
    let (temp, input) = fixture();
    let dest = create_backup(&temp, &input, Some("correct horse"));
    let work = temp.path().join("work");
    assert!(matches!(
        verify(&dest, &work, Some("wrong horse")),
        Err(BackupError::WrongPassphrase)
    ));
    assert_eq!(fs::read_dir(work).expect("work exists").count(), 0);
}
