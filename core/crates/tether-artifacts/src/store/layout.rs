use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ArtifactError;
use crate::model::{Artifact, ArtifactId, ArtifactKind, ArtifactSummary, Metadata, Revision};
use crate::payload::{ArtifactPayload, TextFormat};

pub(super) const LEGACY_FILE_NAME: &str = "artifacts.json";
pub(super) const ITEMS_DIR_NAME: &str = "items";
pub(super) const MIGRATING_DIR_NAME: &str = "items.migrating";
pub(super) const SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ArtifactMeta {
    #[serde(default = "default_schema_version")]
    pub(super) schema_version: u32,
    pub(super) id: ArtifactId,
    pub(super) kind: ArtifactKind,
    pub(super) title: String,
    #[serde(default)]
    pub(super) description: String,
    #[serde(default)]
    pub(super) tags: Vec<String>,
    #[serde(default)]
    pub(super) source: Option<crate::model::SourceLink>,
    #[serde(default)]
    pub(super) source_project_id: Option<String>,
    #[serde(default)]
    pub(super) source_session_id: Option<String>,
    pub(super) created_at: u64,
    pub(super) updated_at: u64,
    pub(super) revision: u64,
    #[serde(default)]
    pub(super) format: Option<TextFormat>,
    #[serde(default)]
    pub(super) history: Vec<RevisionIndex>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct RevisionIndex {
    pub(super) number: u64,
    pub(super) updated_at: u64,
    pub(super) digest: String,
    #[serde(default)]
    pub(super) author: String,
    #[serde(default)]
    pub(super) note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) bytes: Option<u64>,
}

impl ArtifactMeta {
    pub(super) fn from_artifact(artifact: &Artifact, history: Vec<RevisionIndex>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: artifact.id.clone(),
            kind: artifact.kind,
            title: artifact.metadata.title.clone(),
            description: artifact.metadata.description.clone(),
            tags: artifact.metadata.tags.clone(),
            source: artifact.metadata.source.clone(),
            source_project_id: artifact.metadata.source_project_id.clone(),
            source_session_id: artifact.metadata.source_session_id.clone(),
            created_at: artifact.created_at,
            updated_at: artifact.updated_at,
            revision: artifact.revision,
            format: match &artifact.payload {
                ArtifactPayload::Text(payload) => Some(payload.format),
                _ => None,
            },
            history,
        }
    }

    pub(super) fn metadata(&self) -> Metadata {
        Metadata {
            title: self.title.clone(),
            description: self.description.clone(),
            tags: self.tags.clone(),
            source: self.source.clone(),
            source_project_id: self.source_project_id.clone(),
            source_session_id: self.source_session_id.clone(),
        }
    }

    pub(super) fn history(&self) -> Vec<Revision> {
        self.history.iter().map(RevisionIndex::revision).collect()
    }

    pub(super) fn summary(&self) -> ArtifactSummary {
        ArtifactSummary {
            id: self.id.clone(),
            kind: self.kind,
            title: self.title.clone(),
            revision: self.revision,
            updated_at: self.updated_at,
            format: self.format,
        }
    }
}

impl RevisionIndex {
    pub(super) fn from_revision(revision: &Revision, payload: &ArtifactPayload) -> Self {
        Self {
            number: revision.number,
            updated_at: revision.updated_at,
            digest: revision.digest.clone(),
            author: revision.author.clone(),
            note: revision.note.clone(),
            bytes: match payload {
                ArtifactPayload::Text(payload) => Some(payload.text.len() as u64),
                _ => None,
            },
        }
    }

    pub(super) fn revision(&self) -> Revision {
        Revision {
            number: self.number,
            updated_at: self.updated_at,
            digest: self.digest.clone(),
            snapshot: String::new(),
            author: self.author.clone(),
            note: self.note.clone(),
        }
    }
}

pub(super) fn items_path(store: &super::ArtifactStore) -> PathBuf {
    store.root.join(ITEMS_DIR_NAME)
}

pub(super) fn migrating_path(store: &super::ArtifactStore) -> PathBuf {
    store.root.join(MIGRATING_DIR_NAME)
}

pub(super) fn legacy_path(store: &super::ArtifactStore) -> PathBuf {
    store.root.join(LEGACY_FILE_NAME)
}

pub(super) fn item_path(store: &super::ArtifactStore, id: &ArtifactId) -> PathBuf {
    items_path(store).join(id.as_str())
}

pub(super) fn meta_path(folder: &Path) -> PathBuf {
    folder.join("meta.json")
}

pub(super) fn payload_path(folder: &Path) -> PathBuf {
    folder.join("payload.json")
}

pub(super) fn revisions_path(folder: &Path) -> PathBuf {
    folder.join("revisions")
}

pub(super) fn revision_path(folder: &Path, number: u64) -> PathBuf {
    revisions_path(folder).join(format!("{number}.json"))
}

pub(super) fn read_meta(
    store: &super::ArtifactStore,
    id: &ArtifactId,
) -> Result<ArtifactMeta, ArtifactError> {
    let folder = item_path(store, id);
    parse_meta(&fs::read(meta_path(&folder))?)
}

fn parse_meta(bytes: &[u8]) -> Result<ArtifactMeta, ArtifactError> {
    let meta: ArtifactMeta = serde_json::from_slice(bytes)?;
    if meta.schema_version > SCHEMA_VERSION {
        return Err(ArtifactError::UnsupportedSchema {
            found: meta.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(meta)
}

fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

pub(super) fn read_payload(
    store: &super::ArtifactStore,
    id: &ArtifactId,
) -> Result<ArtifactPayload, ArtifactError> {
    let folder = item_path(store, id);
    let payload: ArtifactPayload = serde_json::from_slice(&fs::read(payload_path(&folder))?)?;
    Ok(payload)
}

pub(super) fn read_artifact(
    store: &super::ArtifactStore,
    id: &ArtifactId,
) -> Result<Artifact, ArtifactError> {
    let meta = read_meta(store, id).map_err(|error| match error {
        ArtifactError::Io(ref io) if io.kind() == std::io::ErrorKind::NotFound => {
            ArtifactError::NotFound(id.to_string())
        }
        other => other,
    })?;
    let payload = read_payload(store, id)?;
    if payload.kind() != meta.kind {
        return Err(ArtifactError::Invalid(
            "The artifact kind does not match its payload.".into(),
        ));
    }
    Ok(Artifact {
        id: meta.id.clone(),
        kind: meta.kind,
        metadata: meta.metadata(),
        payload,
        revision: meta.revision,
        created_at: meta.created_at,
        updated_at: meta.updated_at,
        history: meta.history(),
    })
}

pub(super) fn read_all_metadata(
    store: &super::ArtifactStore,
) -> Result<Vec<ArtifactMeta>, ArtifactError> {
    let mut entries = fs::read_dir(items_path(store))?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    entries
        .into_iter()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| meta_path(&entry.path()).exists())
        .map(|entry| parse_meta(&fs::read(meta_path(&entry.path()))?))
        .collect()
}

pub(super) fn write_meta(
    store: &super::ArtifactStore,
    id: &ArtifactId,
    meta: &ArtifactMeta,
) -> Result<(), ArtifactError> {
    let folder = item_path(store, id);
    write_json_atomic(&meta_path(&folder), meta)
}

pub(super) fn write_new_artifact(
    store: &super::ArtifactStore,
    artifact: &Artifact,
    history: &[RevisionIndex],
) -> Result<(), ArtifactError> {
    let folder = item_path(store, &artifact.id);
    fs::create_dir_all(revisions_path(&folder))?;
    for revision in history {
        let snapshot = artifact
            .history
            .iter()
            .find(|item| item.number == revision.number)
            .map(|item| item.snapshot.as_bytes())
            .unwrap_or_default();
        write_atomic(&revision_path(&folder, revision.number), snapshot)?;
    }
    let meta = ArtifactMeta::from_artifact(artifact, history.to_vec());
    write_meta(store, &artifact.id, &meta)?;
    if let Err(error) = write_payload(store, &artifact.id, &artifact.payload) {
        drop(fs::remove_file(meta_path(&folder)));
        return Err(error);
    }
    Ok(())
}

pub(super) fn write_migrated_artifact(
    root: &Path,
    artifact: &Artifact,
    history: &[RevisionIndex],
) -> Result<(), ArtifactError> {
    let folder = root.join(artifact.id.as_str());
    fs::create_dir_all(revisions_path(&folder))?;
    for revision in &artifact.history {
        write_atomic(
            &revision_path(&folder, revision.number),
            revision.snapshot.as_bytes(),
        )?;
    }
    let meta = ArtifactMeta::from_artifact(artifact, history.to_vec());
    write_json_atomic(&meta_path(&folder), &meta)?;
    if let Err(error) = write_json_atomic(&payload_path(&folder), &artifact.payload) {
        drop(fs::remove_file(meta_path(&folder)));
        return Err(error);
    }
    Ok(())
}

pub(super) fn write_revision(
    store: &super::ArtifactStore,
    id: &ArtifactId,
    number: u64,
    snapshot: &str,
) -> Result<(), ArtifactError> {
    let folder = item_path(store, id);
    fs::create_dir_all(revisions_path(&folder))?;
    write_atomic(&revision_path(&folder, number), snapshot.as_bytes())
}

pub(super) fn write_payload(
    store: &super::ArtifactStore,
    id: &ArtifactId,
    payload: &ArtifactPayload,
) -> Result<(), ArtifactError> {
    write_json_atomic(&payload_path(&item_path(store, id)), payload)
}

pub(super) fn remove_revision_files(
    store: &super::ArtifactStore,
    id: &ArtifactId,
    kept: &[RevisionIndex],
) {
    let folder = item_path(store, id);
    let kept = kept
        .iter()
        .map(|revision| revision.number)
        .collect::<std::collections::HashSet<_>>();
    if let Ok(entries) = fs::read_dir(revisions_path(&folder)) {
        for entry in entries.flatten() {
            remove_revision_if_dropped(&entry.path(), &kept);
        }
    }
}

fn remove_revision_if_dropped(path: &Path, kept: &std::collections::HashSet<u64>) {
    let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
        return;
    };
    if path.extension().and_then(|value| value.to_str()) != Some("json") {
        return;
    }
    let Ok(number) = stem.parse::<u64>() else {
        return;
    };
    if !kept.contains(&number) {
        drop(fs::remove_file(path));
    }
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), ArtifactError> {
    write_atomic(path, &serde_json::to_vec(value)?)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ArtifactError> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)?;
    Ok(())
}
