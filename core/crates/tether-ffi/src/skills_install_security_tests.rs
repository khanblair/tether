use super::{SkillDownloader, SkillScopeView, SkillsRuntime, SkillsRuntimeError};
use std::fs;
use std::io::{Cursor, Write};
use std::sync::Arc;
use tether_store::{Store, project_dir};
use tether_types::ProjectId;
use zip::ZipWriter;
use zip::write::{FileOptions, SimpleFileOptions};

struct FakeDownloader(Vec<u8>);

impl SkillDownloader for FakeDownloader {
    fn download(&self, _url: &str) -> Result<Vec<u8>, SkillsRuntimeError> {
        Ok(self.0.clone())
    }
}

enum ZipEntry {
    File(&'static str, Vec<u8>),
    Symlink(&'static str, &'static str),
}

fn zip_bytes(entries: &[ZipEntry]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for entry in entries {
        match entry {
            ZipEntry::File(name, body) => {
                let options: SimpleFileOptions = FileOptions::default();
                writer.start_file(*name, options).unwrap();
                writer.write_all(body).unwrap();
            }
            ZipEntry::Symlink(name, target) => {
                let options: SimpleFileOptions = FileOptions::default();
                writer.add_symlink(*name, *target, options).unwrap();
            }
        }
    }
    writer.finish().unwrap().into_inner()
}

fn replace_bytes(bytes: &mut [u8], from: &[u8], to: &[u8]) -> usize {
    let mut replaced = 0;
    for index in 0..=bytes.len().saturating_sub(from.len()) {
        if bytes[index..index + from.len()] == *from {
            bytes[index..index + from.len()].copy_from_slice(to);
            replaced += 1;
        }
    }
    replaced
}

fn duplicate_zip_bytes() -> Vec<u8> {
    let mut bytes = zip_bytes(&[
        ZipEntry::File("clean/SKILL.md", b"one".to_vec()),
        ZipEntry::File("clean/other.md", b"two".to_vec()),
    ]);
    assert_eq!(replace_bytes(&mut bytes, b"other.md", b"SKILL.md"), 2);
    bytes
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table covers every hostile archive boundary"
)]
fn hostile_zip_entries_are_refused_without_writing_outside_quarantine() {
    let cases = [
        (
            "absolute name",
            zip_bytes(&[
                ZipEntry::File("clean/SKILL.md", b"valid".to_vec()),
                ZipEntry::File("/etc/x", b"escape".to_vec()),
            ]),
            "escape",
        ),
        (
            "parent segment",
            zip_bytes(&[
                ZipEntry::File("clean/SKILL.md", b"valid".to_vec()),
                ZipEntry::File("../evil", b"escape".to_vec()),
            ]),
            "evil",
        ),
        (
            "backslash separator",
            zip_bytes(&[
                ZipEntry::File("clean/SKILL.md", b"valid".to_vec()),
                ZipEntry::File("..\\evil", b"escape".to_vec()),
            ]),
            "evil",
        ),
        ("duplicate entry", duplicate_zip_bytes(), "clean"),
        (
            "symlink entry",
            zip_bytes(&[
                ZipEntry::File("clean/SKILL.md", b"valid".to_vec()),
                ZipEntry::Symlink("clean/escape", "/etc"),
            ]),
            "escape",
        ),
        (
            "file used as folder",
            zip_bytes(&[
                ZipEntry::File("a", b"file".to_vec()),
                ZipEntry::File("a/b", b"child".to_vec()),
            ]),
            "a",
        ),
        (
            "oversized entry",
            zip_bytes(&[ZipEntry::File(
                "clean/SKILL.md",
                vec![
                    0;
                    usize::try_from(super::LIMITS.max_file_bytes)
                        .map_or(usize::MAX, |size| size.saturating_add(1))
                ],
            )]),
            "clean",
        ),
    ];

    for (case, mut bytes, outside_name) in cases {
        if case == "backslash separator" {
            let replaced = replace_bytes(&mut bytes, b"..\\evil", b"..\\evil");
            assert_eq!(replaced, 2, "{case} fixture was not encoded twice");
        }
        let dir = tempfile::tempdir().unwrap();
        let runtime = SkillsRuntime::new(dir.path().join("skills").to_str().unwrap()).unwrap();
        let outside = dir.path().join(outside_name);
        let result = runtime.preview_bytes(&bytes, case.into());

        assert!(result.is_err(), "{case} was accepted: {result:?}");
        assert!(!outside.exists(), "{case} wrote outside staging");
        assert!(
            !runtime.root.join(".quarantine").exists()
                || fs::read_dir(runtime.root.join(".quarantine"))
                    .unwrap()
                    .next()
                    .is_none(),
            "{case} left staged files"
        );
    }

    let mut nul_bytes = zip_bytes(&[
        ZipEntry::File("clean/SKILL.md", b"valid".to_vec()),
        ZipEntry::File("clean/nul-name", b"escape".to_vec()),
    ]);
    assert_eq!(
        replace_bytes(&mut nul_bytes, b"nul-name", b"nul\0name"),
        2,
        "NUL fixture was not encoded twice"
    );
    let dir = tempfile::tempdir().unwrap();
    let runtime = SkillsRuntime::new(dir.path().join("skills").to_str().unwrap()).unwrap();
    let result = runtime.preview_bytes(&nul_bytes, "NUL byte".into());
    assert!(result.is_err(), "NUL byte entry was accepted: {result:?}");
    assert!(!dir.path().join("name").exists());
}

#[test]
fn github_skill_urls_accept_expected_forms_and_reject_unsafe_forms() {
    let accepted = [
        (
            "https://github.com/owner/repo",
            ("owner", "repo", None, None),
        ),
        (
            "https://github.com/owner/repo.git",
            ("owner", "repo", None, None),
        ),
        (
            "https://github.com/owner/repo/tree/branch/path/to/skill",
            ("owner", "repo", Some("branch"), Some("path/to/skill")),
        ),
        (
            "https://github.com/owner/repo/",
            ("owner", "repo", None, None),
        ),
    ];
    for (url, expected) in accepted {
        let parsed = super::github_url::parse_github_url(url).unwrap();
        assert_eq!(
            (
                parsed.0.as_str(),
                parsed.1.as_str(),
                parsed.2.as_deref(),
                parsed.3.as_deref()
            ),
            expected,
            "{url}"
        );
    }

    let rejected = [
        "https://gitlab.com/owner/repo",
        "http://github.com/owner/repo",
        "https://user:pw@github.com/owner/repo",
        "https://github.com/owner",
        "https://github.com//repo",
        "https://github.com/owner/",
        "https://github.com/owner/repo/tree/branch/../skill",
        "https://github.com.evil.example/owner/repo",
    ];
    for url in rejected {
        assert!(
            super::github_url::parse_github_url(url).is_err(),
            "{url} was accepted"
        );
    }
}

fn project_id(app: &std::path::Path, trusted: bool) -> ProjectId {
    let database = app.join("databases/tether.db");
    let mut store = Store::open(&database).unwrap();
    let project = store.create_project("Trusted project", 1).unwrap();
    if trusted {
        store.trust_project(&project.id, 2).unwrap();
    }
    project.id
}

#[test]
fn project_install_requires_trust_and_does_not_write_user_scope() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    let database = app.join("databases/tether.db");
    let project_id = project_id(&app, true);
    let runtime = SkillsRuntime::with_database(
        app.join("files/skills").to_str().unwrap(),
        database.to_str().unwrap(),
    )
    .unwrap();
    let source = app.join("source");
    fs::create_dir_all(source.join("project-skill")).unwrap();
    fs::write(
        source.join("project-skill/SKILL.md"),
        "---\nname: project-skill\ndescription: Review files.\n---\nProject body.",
    )
    .unwrap();
    let zip = app.join("source.zip");
    tether_workspace::archive::create_zip(
        &source,
        &zip,
        &tether_workspace::archive::CreateOptions::default(),
        &|| false,
    )
    .unwrap();
    let view = runtime
        .preview_with(
            "https://github.com/owner/repo".into(),
            Arc::new(FakeDownloader(fs::read(zip).unwrap())),
            "GitHub".into(),
        )
        .unwrap();

    runtime
        .approve_skill_install(
            view.id,
            SkillScopeView::Project {
                project_id: project_id.as_str().to_owned(),
            },
        )
        .unwrap();

    let store = Store::open(&database).unwrap();
    let project = store.load_project(&project_id).unwrap().unwrap();
    assert!(
        project_dir(&app.join("files/workspaces"), &project)
            .join(".tether/skills/project-skill")
            .exists()
    );
    assert!(!app.join("files/skills/project-skill").exists());
}
