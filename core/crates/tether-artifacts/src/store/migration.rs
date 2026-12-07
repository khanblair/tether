use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::ArtifactError;
use crate::model::Artifact;
use crate::payload::ArtifactPayload;

use super::layout::{
    self, ArtifactMeta, RevisionIndex, items_path, meta_path, migrating_path, payload_path,
    read_meta, revision_path, revisions_path,
};

const LEGACY_SCHEMA_VERSION: u32 = 1;

#[derive(Deserialize)]
struct LegacyDatabase {
    artifacts: Vec<Artifact>,
}

#[derive(Deserialize)]
struct SchemaHeader {
    #[serde(default)]
    schema_version: u32,
}

pub(super) fn migrate(store: &super::ArtifactStore) -> Result<(), ArtifactError> {
    let migrating = migrating_path(store);
    if migrating.exists() {
        fs::remove_dir_all(&migrating)?;
    }
    fs::create_dir(&migrating)?;
    let result = migrate_contents(store, &migrating);
    if let Err(error) = result {
        remove_migrating(&migrating);
        return Err(error);
    }
    if let Err(error) = fs::rename(&migrating, items_path(store)) {
        remove_migrating(&migrating);
        return Err(error.into());
    }
    fs::remove_file(layout::legacy_path(store))?;
    Ok(())
}

fn migrate_contents(store: &super::ArtifactStore, migrating: &Path) -> Result<(), ArtifactError> {
    let database = read_legacy(store)?;
    for artifact in &database.artifacts {
        let history = migration_history(artifact)?;
        layout::write_migrated_artifact(migrating, artifact, &history)?;
        verify_migrated(migrating, artifact)?;
    }
    Ok(())
}

fn read_legacy(store: &super::ArtifactStore) -> Result<LegacyDatabase, ArtifactError> {
    let bytes = fs::read(layout::legacy_path(store))?;
    let header: SchemaHeader = serde_json::from_slice(&bytes)?;
    if header.schema_version > LEGACY_SCHEMA_VERSION {
        return Err(ArtifactError::UnsupportedSchema {
            found: header.schema_version,
            supported: LEGACY_SCHEMA_VERSION,
        });
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn migration_history(artifact: &Artifact) -> Result<Vec<RevisionIndex>, ArtifactError> {
    artifact
        .history
        .iter()
        .map(|revision| {
            let payload: ArtifactPayload = serde_json::from_str(&revision.snapshot)?;
            Ok(RevisionIndex::from_revision(revision, &payload))
        })
        .collect()
}

fn verify_migrated(migrating: &Path, source: &Artifact) -> Result<(), ArtifactError> {
    let folder = migrating.join(source.id.as_str());
    let meta = read_meta_from_folder(&folder)?;
    let payload: ArtifactPayload = serde_json::from_slice(&fs::read(folder.join("payload.json"))?)?;
    let loaded = read_artifact_from_folder(&meta, payload)?;
    if loaded.id != source.id
        || loaded.kind != source.kind
        || loaded.metadata != source.metadata
        || loaded.created_at != source.created_at
        || loaded.updated_at != source.updated_at
        || loaded.revision != source.revision
        || loaded.payload != source.payload
        || !same_history(&loaded, source)
    {
        return Err(ArtifactError::Invalid(
            "artifact migration verification failed".into(),
        ));
    }
    Ok(())
}

fn same_history(left: &Artifact, right: &Artifact) -> bool {
    left.history.len() == right.history.len()
        && left
            .history
            .iter()
            .zip(&right.history)
            .all(|(left, right)| {
                left.number == right.number
                    && left.updated_at == right.updated_at
                    && left.digest == right.digest
                    && left.author == right.author
                    && left.note == right.note
            })
}

fn read_meta_from_folder(folder: &Path) -> Result<ArtifactMeta, ArtifactError> {
    Ok(serde_json::from_slice(&fs::read(meta_path(folder))?)?)
}

fn read_artifact_from_folder(
    meta: &ArtifactMeta,
    payload: ArtifactPayload,
) -> Result<Artifact, ArtifactError> {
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

pub(super) fn clean_items(store: &super::ArtifactStore) -> Result<(), ArtifactError> {
    let entries = fs::read_dir(items_path(store))?.collect::<Result<Vec<_>, _>>()?;
    for entry in entries {
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let folder = entry.path();
        if !meta_path(&folder).exists() {
            remove_folder(&folder);
            continue;
        }
        let meta = read_meta(store, &meta_id(&folder)?)?;
        repair_payload(store, &folder, &meta)?;
        clean_orphan_revisions(&folder, &meta);
    }
    Ok(())
}

fn repair_payload(
    store: &super::ArtifactStore,
    folder: &Path,
    meta: &ArtifactMeta,
) -> Result<(), ArtifactError> {
    let Some(expected_revision) = meta
        .history
        .last()
        .filter(|revision| revision.number == meta.revision)
    else {
        return Ok(());
    };
    let snapshot = match fs::read(revision_path(folder, meta.revision))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ArtifactPayload>(&bytes).ok())
    {
        Some(snapshot) if snapshot.kind() == meta.kind => snapshot,
        _ => return Ok(()),
    };
    let payload_matches = fs::read(payload_path(folder))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ArtifactPayload>(&bytes).ok())
        .map(|payload| super::payload_digest(&payload))
        .transpose()?
        .is_some_and(|digest| digest == expected_revision.digest);
    if !payload_matches {
        layout::write_payload(store, &meta.id, &snapshot)?;
    }
    Ok(())
}

fn meta_id(folder: &Path) -> Result<crate::model::ArtifactId, ArtifactError> {
    Ok(serde_json::from_slice::<ArtifactMeta>(&fs::read(meta_path(folder))?)?.id)
}

fn clean_orphan_revisions(folder: &Path, meta: &ArtifactMeta) {
    let kept = meta
        .history
        .iter()
        .map(|revision| format!("{}.json", revision.number))
        .collect::<std::collections::HashSet<_>>();
    let Ok(entries) = fs::read_dir(revisions_path(folder)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !kept.contains(&name.to_string_lossy().to_string()) {
            drop(fs::remove_file(entry.path()));
        }
    }
}

fn remove_folder(folder: &Path) {
    drop(fs::remove_dir_all(folder));
}

fn remove_migrating(path: &Path) {
    drop(fs::remove_dir_all(path));
}
