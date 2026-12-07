use std::fs;
use std::path::{Path, PathBuf};

use super::ArtifactStore;
use super::layout::{meta_path, payload_path, revision_path};
use crate::model::{Artifact, ArtifactId};
use crate::payload::{ArtifactPayload, TextFormat, TextPayload};
use tempfile::tempdir;

#[test]
fn open_repairs_payload_after_committed_meta() {
    let directory = tempdir().unwrap();
    let store = ArtifactStore::open(directory.path()).unwrap();
    let created = create_text(&store, "old");
    let folder = artifact_folder(directory.path(), &created.id);
    let old_payload = fs::read(payload_path(&folder)).unwrap();
    let saved = store
        .save_text(&created.id, 1, "new".into(), "agent", None)
        .unwrap();
    fs::write(payload_path(&folder), old_payload).unwrap();
    drop(store);

    let reopened = ArtifactStore::open(directory.path()).unwrap();
    let loaded = reopened.get(&saved.id).unwrap();
    assert_eq!(loaded.revision, 2);
    assert_eq!(text_of(&loaded), "new");
    assert!(revision_path(&folder, 2).exists());
}

#[test]
fn open_repairs_payload_before_removing_orphan_revision() {
    let directory = tempdir().unwrap();
    let store = ArtifactStore::open(directory.path()).unwrap();
    let created = create_text(&store, "old");
    let folder = artifact_folder(directory.path(), &created.id);
    let old_meta = fs::read(meta_path(&folder)).unwrap();
    let saved = store
        .save_text(&created.id, 1, "new".into(), "agent", None)
        .unwrap();
    let new_payload = fs::read(payload_path(&folder)).unwrap();
    fs::write(meta_path(&folder), old_meta).unwrap();
    fs::write(payload_path(&folder), new_payload).unwrap();
    assert!(revision_path(&folder, saved.revision).exists());
    drop(store);

    let reopened = ArtifactStore::open(directory.path()).unwrap();
    let loaded = reopened.get(&created.id).unwrap();
    assert_eq!(loaded.revision, 1);
    assert_eq!(text_of(&loaded), "old");
    assert!(!revision_path(&folder, saved.revision).exists());

    let saved_again = reopened
        .save_text(&created.id, 1, "after repair".into(), "agent", None)
        .unwrap();
    assert_eq!(saved_again.revision, 2);
    assert_eq!(text_of(&reopened.get(&created.id).unwrap()), "after repair");
}

#[test]
fn open_repairs_corrupt_payload_from_current_revision() {
    let directory = tempdir().unwrap();
    let store = ArtifactStore::open(directory.path()).unwrap();
    let created = create_text(&store, "old");
    let folder = artifact_folder(directory.path(), &created.id);
    let saved = store
        .save_text(&created.id, 1, "new".into(), "agent", None)
        .unwrap();
    fs::write(payload_path(&folder), b"garbage").unwrap();
    drop(store);

    let reopened = ArtifactStore::open(directory.path()).unwrap();
    let loaded = reopened.get(&created.id).unwrap();
    assert_eq!(loaded.revision, saved.revision);
    assert_eq!(text_of(&loaded), "new");
}

fn create_text(store: &ArtifactStore, text: &str) -> Artifact {
    store
        .create_text(
            "Notes",
            TextPayload {
                format: TextFormat::Document,
                language: None,
                text: text.into(),
            },
            None,
            None,
            "agent",
            None,
        )
        .unwrap()
}

fn artifact_folder(root: &Path, id: &ArtifactId) -> PathBuf {
    root.join("items").join(id.as_str())
}

fn text_of(artifact: &Artifact) -> &str {
    let ArtifactPayload::Text(payload) = &artifact.payload else {
        panic!("expected a Text artifact");
    };
    &payload.text
}
