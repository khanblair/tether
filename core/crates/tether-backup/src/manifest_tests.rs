use crate::BackupError;
use crate::manifest::{
    BackupFile, BackupManifest, BackupProject, FORMAT, MANIFEST_PATH, is_safe_relative_path,
};

fn hash() -> String {
    "a".repeat(64)
}

fn valid_manifest() -> BackupManifest {
    BackupManifest {
        format: FORMAT,
        app_version: "0.0.4".to_owned(),
        schema_version: 3,
        created_at_ms: 1_735_689_600_000,
        includes_checkpoints: true,
        files: vec![BackupFile {
            path: "projects/demo.zip".to_owned(),
            bytes: 12,
            sha256: hash(),
        }],
        projects: vec![BackupProject {
            id: "demo_project-1".to_owned(),
            name: "Demo".to_owned(),
            file: "projects/demo.zip".to_owned(),
            bytes: 12,
            sha256: hash(),
        }],
    }
}

fn assert_invalid(manifest: &BackupManifest) {
    assert!(matches!(
        manifest.validate(),
        Err(BackupError::InvalidManifest { .. })
    ));
}

#[test]
fn valid_manifest_round_trips_through_json() {
    let manifest = valid_manifest();
    let json = manifest.to_json().expect("manifest serializes");
    let parsed = BackupManifest::from_json(&json).expect("manifest parses");

    assert_eq!(parsed, manifest);
    assert_eq!(MANIFEST_PATH, "tether-backup.json");
}

#[test]
fn rejects_invalid_format() {
    let mut manifest = valid_manifest();
    manifest.format = FORMAT + 1;

    assert_invalid(&manifest);
}

#[test]
fn rejects_unsafe_paths() {
    for path in [
        "",
        "/db/file",
        "db/../file",
        "db\\file",
        "db/file\0x",
        "C:/db/file",
        "other/file",
        "db/",
    ] {
        let mut manifest = valid_manifest();
        manifest.files[0].path = path.to_owned();
        manifest.projects[0].file = path.to_owned();
        assert_invalid(&manifest);
    }
}

#[test]
fn rejects_duplicate_paths() {
    let mut manifest = valid_manifest();
    manifest.files.push(BackupFile {
        path: manifest.files[0].path.clone(),
        bytes: 12,
        sha256: hash(),
    });

    assert_invalid(&manifest);
}

#[test]
fn rejects_non_lowercase_sha256() {
    let mut manifest = valid_manifest();
    manifest.files[0].sha256 = "A".repeat(64);

    assert_invalid(&manifest);
}

#[test]
fn rejects_too_many_files() {
    let mut manifest = valid_manifest();
    manifest.files = (0..100_001)
        .map(|index| BackupFile {
            path: format!("db/{index}.sqlite"),
            bytes: 1,
            sha256: hash(),
        })
        .collect();

    assert_invalid(&manifest);
}

#[test]
fn rejects_unknown_project_file_and_invalid_id() {
    let mut missing_file = valid_manifest();
    missing_file.projects[0].file = "projects/missing.zip".to_owned();
    assert_invalid(&missing_file);

    let mut trailing_separator = valid_manifest();
    trailing_separator.projects[0].file = "projects/".to_owned();
    assert_invalid(&trailing_separator);

    let mut invalid_id = valid_manifest();
    invalid_id.projects[0].id = "bad id".to_owned();
    assert_invalid(&invalid_id);
}

#[test]
fn rejects_missing_required_json_fields() {
    let json = r#"{"format":1,"app_version":"0.0.4"}"#;

    assert!(matches!(
        BackupManifest::from_json(json),
        Err(BackupError::InvalidManifest { .. })
    ));
}

#[test]
fn ignores_unknown_json_fields() {
    let mut json = valid_manifest().to_json().expect("manifest serializes");
    json.push('\n');
    let json = json
        .trim_end_matches('\n')
        .strip_suffix('}')
        .expect("serialized manifest is an object")
        .to_owned()
        + r#","future":true}"#;

    assert!(BackupManifest::from_json(&json).is_ok());
}

#[test]
fn rejects_oversized_json() {
    let json = format!("{}{}", " ".repeat(8 * 1024 * 1024), "{}");

    assert!(matches!(
        BackupManifest::from_json(&json),
        Err(BackupError::InvalidManifest { .. })
    ));
}

#[test]
fn safe_relative_paths_use_the_backup_roots() {
    for path in [
        "db/tether.db",
        "memory/MEMORY.md",
        "skills/a/SKILL.md",
        "artifacts/artifacts.json",
        "projects/p.zip",
        "blobs/a",
    ] {
        assert!(is_safe_relative_path(path));
    }
    for path in ["", "../db/file", "/db/file", "tmp/file", "db\\file", "db/"] {
        assert!(!is_safe_relative_path(path));
    }
}
