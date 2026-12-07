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

/// Path of the saved library file below a store root.
fn library_file(root: &Path) -> PathBuf {
    root.join(FILE_NAME)
}

/// Reads the saved library file as generic JSON.
fn saved_json(root: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(library_file(root)).unwrap()).unwrap()
}

#[test]
fn fresh_library_writes_schema_version_one() {
    let dir = tempdir().unwrap();
    let _store = ArtifactStore::open(dir.path()).unwrap();
    assert_eq!(saved_json(dir.path())["schema_version"], 1);
}

#[test]
fn old_format_library_opens_and_is_upgraded_in_place() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let docs = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("first"))
        .unwrap();
    let sheet = store
        .create(
            ArtifactKind::Sheets,
            meta("Budget"),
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
    let saved = (store.get(&docs.id).unwrap(), store.get(&sheet.id).unwrap());
    drop(store);

    // Remove the version field so the file looks like one written before versioning.
    let mut json = saved_json(dir.path());
    let artifacts_before = json["artifacts"].clone();
    json.as_object_mut().unwrap().remove("schema_version");
    std::fs::write(
        library_file(dir.path()),
        serde_json::to_vec_pretty(&json).unwrap(),
    )
    .unwrap();

    let store = ArtifactStore::open(dir.path()).unwrap();
    assert_eq!(store.get(&docs.id).unwrap(), saved.0);
    assert_eq!(store.get(&sheet.id).unwrap(), saved.1);
    assert_eq!(store.list(None).unwrap().len(), 2);
    let upgraded = saved_json(dir.path());
    assert_eq!(upgraded["schema_version"], 1);
    assert_eq!(upgraded["artifacts"], artifacts_before);
}

#[test]
fn pretty_printed_library_opens_and_compact_write_round_trips() {
    let dir = tempdir().unwrap();
    let store = ArtifactStore::open(dir.path()).unwrap();
    let created = store
        .create(ArtifactKind::Docs, meta("Brief"), paragraph("first"))
        .unwrap();
    let pretty = serde_json::to_vec_pretty(&saved_json(dir.path())).unwrap();
    std::fs::write(library_file(dir.path()), pretty).unwrap();
    drop(store);

    let store = ArtifactStore::open(dir.path()).unwrap();
    let saved = store
        .save(&created.id, 1, meta("Brief"), paragraph("second"))
        .unwrap();
    let compact = std::fs::read(library_file(dir.path())).unwrap();

    assert!(!compact.contains(&b'\n'));
    assert_eq!(
        ArtifactStore::open(dir.path())
            .unwrap()
            .get(&created.id)
            .unwrap(),
        saved
    );
}

#[test]
fn library_from_a_newer_build_is_refused_and_left_unchanged() {
    let dir = tempdir().unwrap();
    drop(ArtifactStore::open(dir.path()).unwrap());
    let mut json = saved_json(dir.path());
    json["schema_version"] = serde_json::json!(99);
    let newer = serde_json::to_vec_pretty(&json).unwrap();
    std::fs::write(library_file(dir.path()), &newer).unwrap();

    let refused = ArtifactStore::open(dir.path());
    assert!(matches!(
        refused,
        Err(ArtifactError::UnsupportedSchema {
            found: 99,
            supported: 1
        })
    ));
    assert_eq!(std::fs::read(library_file(dir.path())).unwrap(), newer);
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
