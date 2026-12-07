use super::*;
use crate::payload::{
    DataPayload, DesignElement, DesignPayload, DocBlock, DocPayload, Sheet, SheetsPayload, Slide,
    SlidesPayload, TableSpec, TextFormat, TextPayload, default_data_view,
};
use crate::test_support::{meta, store};
use crate::validate::MAX_BYTES;
use crate::{ExportFormat, export};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use tempfile::tempdir;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the fixture covers every typed artifact"
)]
fn all_types_create_and_list() {
    let s = store();
    let xs = [
        (
            ArtifactKind::Docs,
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Paragraph { text: "hi".into() }],
            }),
        ),
        (
            ArtifactKind::Slides,
            ArtifactPayload::Slides(SlidesPayload {
                slides: vec![Slide {
                    id: "slide-1".into(),
                    title: "one".into(),
                    body: vec![],
                    notes: String::new(),
                    elements: vec![],
                }],
            }),
        ),
        (
            ArtifactKind::Sheets,
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "S".into(),
                    rows: vec![vec!["a".into()]],
                    formulas: vec![],
                    cell_formats: vec![],
                }],
            }),
        ),
        (
            ArtifactKind::Design,
            ArtifactPayload::Design(DesignPayload {
                width: 10,
                height: 10,
                elements: vec![],
            }),
        ),
        (
            ArtifactKind::Data,
            ArtifactPayload::Data(DataPayload {
                columns: vec!["x".into()],
                rows: vec![vec![1.into()]],
                chart: None,
                query: String::new(),
                view: default_data_view(),
                table: TableSpec::default(),
            }),
        ),
    ];
    for (k, p) in xs {
        s.create(k, meta("x"), p).unwrap();
    }
    assert_eq!(s.list(None).unwrap().len(), 5);
}

#[test]
fn persistence_revision_and_crud() {
    let directory = tempdir().unwrap();
    let store = ArtifactStore::open(directory.path()).unwrap();
    let created = store
        .create(
            ArtifactKind::Docs,
            meta("A"),
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Paragraph { text: "x".into() }],
            }),
        )
        .unwrap();
    drop(store);
    let store = ArtifactStore::open(directory.path()).unwrap();
    assert_eq!(store.get(&created.id).unwrap().revision, 1);
    let renamed = store.rename(&created.id, 1, "B").unwrap();
    assert_eq!(renamed.revision, 2);
    assert!(matches!(
        store.rename(&created.id, 1, "C"),
        Err(ArtifactError::Conflict { .. })
    ));
    let copy = store.duplicate(&created.id, None).unwrap();
    store.delete(&copy.id).unwrap();
}

#[test]
fn snapshot_history_is_bounded_for_large_artifacts() {
    let d = tempdir().unwrap();
    let s = ArtifactStore::open(d.path()).unwrap();
    let mut saved = s
        .create(
            ArtifactKind::Docs,
            meta("A"),
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Paragraph {
                    text: "first".into(),
                }],
            }),
        )
        .unwrap();
    for number in 2..=MAX_REVISIONS + 5 {
        saved = s
            .save(
                &saved.id,
                saved.revision,
                meta("A"),
                ArtifactPayload::Docs(DocPayload {
                    blocks: vec![DocBlock::Paragraph {
                        text: number.to_string(),
                    }],
                }),
            )
            .unwrap();
    }
    let revisions = s.revisions(&saved.id).unwrap();
    assert_eq!(revisions.len(), MAX_REVISIONS);
    assert_eq!(revisions.last().unwrap().number, saved.revision);
}

#[test]
fn validates_and_exports() {
    let s = store();
    let a = s
        .create(
            ArtifactKind::Sheets,
            meta("x"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "S".into(),
                    rows: vec![vec!["a".into()]],
                    formulas: vec![],
                    cell_formats: vec![],
                }],
            }),
        )
        .unwrap();
    assert_ne!(export(&a, ExportFormat::Csv).unwrap(), Vec::<u8>::new());
    assert!(export(&a, ExportFormat::Markdown).is_ok());
    assert!(export(&a, ExportFormat::Pdf).unwrap().starts_with(b"%PDF"));
    assert!(
        s.create(
            ArtifactKind::Docs,
            meta(""),
            ArtifactPayload::Docs(DocPayload { blocks: vec![] })
        )
        .is_err()
    );
}

#[test]
fn slide_elements_survive_save_and_reopen() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let element = DesignElement {
        id: "revenue-label".into(),
        kind: "text".into(),
        x: 20.0,
        y: 30.0,
        width: 100.0,
        height: 40.0,
        text: Some("Revenue".into()),
        fill: Some("#112233".into()),
        path: None,
        source: None,
    };
    let artifact = store
        .create(
            ArtifactKind::Slides,
            meta("Quarterly review"),
            ArtifactPayload::Slides(SlidesPayload {
                slides: vec![Slide {
                    id: "overview".into(),
                    title: "Overview".into(),
                    body: vec![],
                    notes: String::new(),
                    elements: vec![element.clone()],
                }],
            }),
        )
        .unwrap();
    drop(store);
    let reopened = ArtifactStore::open(dir.path()).unwrap();
    let ArtifactPayload::Slides(payload) = reopened.get(&artifact.id).unwrap().payload else {
        panic!("saved artifact changed kind");
    };
    assert_eq!(payload.slides[0].elements, vec![element]);
}

/// Builds a docs payload with one paragraph.
fn paragraph(text: impl Into<String>) -> ArtifactPayload {
    ArtifactPayload::Docs(DocPayload {
        blocks: vec![DocBlock::Paragraph { text: text.into() }],
    })
}

fn items_dir(root: &Path) -> PathBuf {
    root.join("items")
}

fn legacy_file(root: &Path) -> PathBuf {
    root.join("artifacts.json")
}

fn write_legacy(root: &Path, artifacts: &[Artifact]) {
    let value = serde_json::json!({"schema_version": 1, "artifacts": artifacts});
    std::fs::write(
        legacy_file(root),
        serde_json::to_vec_pretty(&value).unwrap(),
    )
    .unwrap();
}

fn legacy_text_artifact(id: ArtifactId, title: &str, bodies: &[&str]) -> Artifact {
    let payload = ArtifactPayload::Text(TextPayload {
        format: TextFormat::Document,
        language: None,
        text: bodies.last().unwrap().to_string(),
    });
    let history = bodies
        .iter()
        .enumerate()
        .map(|(index, body)| {
            let payload = ArtifactPayload::Text(TextPayload {
                format: TextFormat::Document,
                language: None,
                text: (*body).to_owned(),
            });
            Revision {
                number: index as u64 + 1,
                updated_at: index as u64 + 10,
                digest: blake3::hash(&serde_json::to_vec(&payload).unwrap())
                    .to_hex()
                    .to_string(),
                snapshot: serde_json::to_string(&payload).unwrap(),
                author: if index == 0 { "agent" } else { "you" }.into(),
                note: Some(format!("note {index}")),
            }
        })
        .collect::<Vec<_>>();
    Artifact {
        id,
        kind: ArtifactKind::Text,
        metadata: meta(title),
        payload,
        revision: bodies.len() as u64,
        created_at: 10,
        updated_at: bodies.len() as u64 + 9,
        history,
    }
}

#[test]
fn migrates_text_history_and_old_artifact_kinds() {
    let dir = tempdir().unwrap();
    let text = legacy_text_artifact(
        ArtifactId::new(),
        "Notes",
        &["one", "two", "three", "four", "five"],
    );
    let docs = Artifact {
        id: ArtifactId::new(),
        kind: ArtifactKind::Docs,
        metadata: meta("Brief"),
        payload: paragraph("body"),
        revision: 1,
        created_at: 20,
        updated_at: 20,
        history: vec![Revision {
            number: 1,
            updated_at: 20,
            digest: "docs-digest".into(),
            snapshot: serde_json::to_string(&paragraph("body")).unwrap(),
            author: "agent".into(),
            note: None,
        }],
    };
    write_legacy(dir.path(), &[text.clone(), docs.clone()]);

    let store = ArtifactStore::open(dir.path()).unwrap();
    let migrated = store.get(&text.id).unwrap();
    assert_eq!(migrated.payload, text.payload);
    assert_eq!(migrated.revision, text.revision);
    assert_eq!(store.text_at_revision(&text.id, 3).unwrap().text, "three");
    assert_eq!(store.revisions(&text.id).unwrap()[2].author, "you");
    assert_eq!(
        store.revisions(&text.id).unwrap()[2].note.as_deref(),
        Some("note 2")
    );
    assert!(items_dir(dir.path()).exists());
    assert!(!legacy_file(dir.path()).exists());
    let before = std::fs::read_dir(items_dir(dir.path())).unwrap().count();
    drop(store);
    ArtifactStore::open(dir.path()).unwrap();
    assert_eq!(
        std::fs::read_dir(items_dir(dir.path())).unwrap().count(),
        before
    );
}

#[test]
fn failed_migration_leaves_legacy_file_and_removes_staging() {
    let dir = tempdir().unwrap();
    let value = serde_json::json!({
        "schema_version": 1,
        "artifacts": [{"id": "bad", "kind": "text", "metadata": {}, "payload": null}]
    });
    std::fs::write(legacy_file(dir.path()), serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(ArtifactStore::open(dir.path()).is_err());
    assert!(legacy_file(dir.path()).exists());
    assert!(!dir.path().join("items.migrating").exists());
}

#[test]
fn existing_items_win_and_stale_legacy_file_is_deleted() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let artifact = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("body"))
        .unwrap();
    drop(store);
    std::fs::write(legacy_file(dir.path()), b"not used").unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    assert_eq!(store.get(&artifact.id).unwrap().metadata.title, "Brief");
    assert!(!legacy_file(dir.path()).exists());
}

#[test]
fn newer_legacy_schema_is_refused_and_left_unchanged() {
    let dir = tempdir().unwrap();
    let newer = br#"{"schema_version":99,"artifacts":[]}"#;
    std::fs::write(legacy_file(dir.path()), newer).unwrap();
    assert!(matches!(
        ArtifactStore::open(dir.path()),
        Err(ArtifactError::UnsupportedSchema {
            found: 99,
            supported: 1
        })
    ));
    assert_eq!(std::fs::read(legacy_file(dir.path())).unwrap(), newer);
}

#[test]
fn empty_title_is_rejected_on_create_and_save() {
    let store = store();
    let blank = store.create(ArtifactKind::Docs, meta("   "), paragraph("hi"));
    assert!(matches!(
        blank,
        Err(ArtifactError::Invalid(ref message)) if message == "The title is empty."
    ));
    let saved = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("hi"))
        .unwrap();
    let blank = store.save(&saved.id, saved.revision, meta(""), paragraph("edited"));
    assert!(matches!(
        blank,
        Err(ArtifactError::Invalid(ref message)) if message == "The title is empty."
    ));
    assert_eq!(store.get(&saved.id).unwrap().revision, 1);
}

#[test]
fn payload_just_over_the_size_cap_is_rejected_on_create_and_save() {
    let store = store();
    let empty_size = serde_json::to_vec(&paragraph("")).unwrap().len();
    let oversized = || paragraph("a".repeat(MAX_BYTES - empty_size + 1));
    let created = store.create(ArtifactKind::Docs, meta("Big"), oversized());
    assert!(matches!(
        created,
        Err(ArtifactError::Oversize { actual, maximum })
            if actual == MAX_BYTES + 1 && maximum == MAX_BYTES
    ));
    let saved = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("hi"))
        .unwrap();
    let edited = store.save(&saved.id, saved.revision, meta("Brief"), oversized());
    assert!(matches!(
        edited,
        Err(ArtifactError::Oversize { actual, maximum })
            if actual == MAX_BYTES + 1 && maximum == MAX_BYTES
    ));
    assert_eq!(store.get(&saved.id).unwrap().revision, 1);
}

#[test]
fn separate_store_handles_keep_concurrent_writes() {
    let directory = tempdir().unwrap();
    let first = Arc::new(ArtifactStore::open(directory.path()).unwrap());
    let second = Arc::new(ArtifactStore::open(directory.path()).unwrap());
    let mut handles = Vec::new();

    for store in [Arc::clone(&first), Arc::clone(&second)] {
        for thread_number in 0..4 {
            let store = Arc::clone(&store);
            handles.push(spawn_artifact_writer(store, thread_number));
        }
    }
    for handle in handles {
        handle.join().unwrap();
    }

    assert_eq!(first.list(None).unwrap().len(), 80);
}

#[test]
fn list_ignores_missing_or_corrupt_payload() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let artifact = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("body"))
        .unwrap();
    let payload = items_dir(dir.path())
        .join(artifact.id.as_str())
        .join("payload.json");
    std::fs::remove_file(payload).unwrap();
    assert_eq!(store.list(None).unwrap()[0].title, "Brief");
    std::fs::write(
        items_dir(dir.path())
            .join(artifact.id.as_str())
            .join("payload.json"),
        b"corrupt",
    )
    .unwrap();
    assert_eq!(store.list(None).unwrap()[0].title, "Brief");
}

#[test]
fn text_versions_use_only_the_history_index() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let artifact = store
        .create_text(
            "Notes",
            TextPayload {
                format: TextFormat::Document,
                language: None,
                text: "body".into(),
            },
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let revisions = dir
        .path()
        .join("items")
        .join(artifact.id.as_str())
        .join("revisions");
    for entry in std::fs::read_dir(&revisions).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    assert_eq!(store.text_versions(&artifact.id).unwrap()[0].bytes, 4);
}

#[test]
fn saving_one_artifact_does_not_touch_another_folder() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let first = store
        .create(ArtifactKind::Docs, meta("A"), paragraph("one"))
        .unwrap();
    let second = store
        .create(ArtifactKind::Docs, meta("B"), paragraph("two"))
        .unwrap();
    let second_folder = items_dir(dir.path()).join(second.id.as_str());
    let before = snapshot_folder(&second_folder);
    store
        .save(&first.id, 1, meta("A"), paragraph("updated"))
        .unwrap();
    assert_eq!(snapshot_folder(&second_folder), before);
}

#[test]
fn delete_removes_the_artifact_folder() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let artifact = store
        .create(ArtifactKind::Docs, meta("A"), paragraph("one"))
        .unwrap();
    let folder = items_dir(dir.path()).join(artifact.id.as_str());
    store.delete(&artifact.id).unwrap();
    assert!(!folder.exists());
}

#[test]
fn open_removes_incomplete_items_and_orphan_revisions() {
    let dir = tempdir().unwrap();
    let items = items_dir(dir.path());
    std::fs::create_dir_all(items.join("crashed")).unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let artifact = store
        .create(ArtifactKind::Docs, meta("A"), paragraph("one"))
        .unwrap();
    drop(store);
    let revisions = items.join(artifact.id.as_str()).join("revisions");
    std::fs::write(revisions.join("999.json"), b"orphan").unwrap();
    ArtifactStore::open(dir.path()).unwrap();
    assert!(!items.join("crashed").exists());
    assert!(!revisions.join("999.json").exists());
}

fn snapshot_folder(folder: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut files = Vec::new();
    collect_files(folder, folder, &mut files);
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn collect_files(
    root: &Path,
    current: &Path,
    files: &mut Vec<(PathBuf, Vec<u8>, std::time::SystemTime)>,
) {
    for entry in std::fs::read_dir(current).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, files);
        } else {
            files.push((
                path.strip_prefix(root).unwrap().to_path_buf(),
                std::fs::read(&path).unwrap(),
                std::fs::metadata(&path).unwrap().modified().unwrap(),
            ));
        }
    }
}

fn spawn_artifact_writer(
    store: Arc<ArtifactStore>,
    thread_number: usize,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for write_number in 0..10 {
            store
                .create_text(
                    format!("artifact-{thread_number}-{write_number}"),
                    TextPayload {
                        format: TextFormat::Document,
                        language: None,
                        text: "body".into(),
                    },
                    None,
                    None,
                    "agent",
                    None,
                )
                .unwrap();
        }
    })
}
