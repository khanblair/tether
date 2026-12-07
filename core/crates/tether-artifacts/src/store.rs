use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::error::ArtifactError;
use crate::model::{Artifact, ArtifactId, ArtifactKind, ArtifactSummary, Metadata, Revision};
use crate::payload::ArtifactPayload;

const MAX_REVISIONS: usize = 10;

mod layout;
mod migration;

#[path = "store_text.rs"]
mod text;

static ARTIFACT_LOCK: Mutex<()> = Mutex::new(());

/// App-private artifact library stored as one folder per artifact.
pub struct ArtifactStore {
    root: PathBuf,
}

impl ArtifactStore {
    /// Opens or creates the library below an app-private root.
    ///
    /// # Errors
    /// Returns an error when the directory, saved data, or migration is unavailable.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ArtifactError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let _guard = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let store = Self { root };
        if layout::items_path(&store).exists() {
            migration::clean_items(&store)?;
            remove_legacy_file(&store)?;
            return Ok(store);
        }
        if layout::migrating_path(&store).exists() {
            fs::remove_dir_all(layout::migrating_path(&store))?;
        }
        if layout::legacy_path(&store).exists() {
            migration::migrate(&store)?;
        } else {
            fs::create_dir(layout::items_path(&store))?;
        }
        Ok(store)
    }

    /// Creates a validated artifact at revision one.
    ///
    /// # Errors
    /// Returns an error for an invalid payload, title, or storage failure.
    pub fn create(
        &self,
        kind: ArtifactKind,
        metadata: Metadata,
        payload: ArtifactPayload,
    ) -> Result<Artifact, ArtifactError> {
        self.create_with_revision(kind, metadata, payload, String::new(), None)
    }

    /// Loads one saved artifact without loading any revision snapshot.
    ///
    /// The returned history entries contain indexed metadata. Their `snapshot` fields are empty;
    /// use the revision-specific Text methods when a body from history is needed.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn get(&self, id: &ArtifactId) -> Result<Artifact, ArtifactError> {
        let _guard = lock_artifacts();
        layout::read_artifact(self, id)
    }

    /// Saves a validated revision when the editor's revision is current.
    ///
    /// # Errors
    /// Returns an error for invalid content, a revision conflict, or storage failure.
    pub fn save(
        &self,
        id: &ArtifactId,
        expected_revision: u64,
        metadata: Metadata,
        payload: ArtifactPayload,
    ) -> Result<Artifact, ArtifactError> {
        self.save_with_revision(
            id,
            expected_revision,
            metadata,
            payload,
            String::new(),
            None,
        )
    }

    /// Saves a new title while preserving the payload.
    ///
    /// # Errors
    /// Returns an error for an unknown ID, revision conflict, or invalid title.
    pub fn rename(
        &self,
        id: &ArtifactId,
        expected_revision: u64,
        title: impl Into<String>,
    ) -> Result<Artifact, ArtifactError> {
        let current = self.get(id)?;
        let title = title.into();
        if current.kind == ArtifactKind::Text {
            return self.rename_text_metadata(id, expected_revision, title);
        }
        let mut metadata = current.metadata;
        metadata.title = title;
        self.save(id, expected_revision, metadata, current.payload)
    }

    /// Creates an independent copy with a new ID.
    ///
    /// # Errors
    /// Returns an error when the source is unavailable or storage fails.
    pub fn duplicate(
        &self,
        id: &ArtifactId,
        title: Option<String>,
    ) -> Result<Artifact, ArtifactError> {
        let artifact = self.get(id)?;
        let mut metadata = artifact.metadata;
        metadata.title = title.unwrap_or_else(|| format!("{} copy", metadata.title));
        self.create(artifact.kind, metadata, artifact.payload)
    }

    /// Deletes one saved artifact and its folder.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn delete(&self, id: &ArtifactId) -> Result<(), ArtifactError> {
        let _guard = lock_artifacts();
        let folder = layout::item_path(self, id);
        if !layout::meta_path(&folder).exists() {
            return Err(ArtifactError::NotFound(id.to_string()));
        }
        fs::remove_dir_all(folder)?;
        Ok(())
    }

    /// Lists saved artifacts, optionally restricted to one kind, without reading payloads.
    ///
    /// # Errors
    /// Returns an error when metadata storage cannot be read.
    pub fn list(&self, kind: Option<ArtifactKind>) -> Result<Vec<ArtifactSummary>, ArtifactError> {
        let _guard = lock_artifacts();
        Ok(layout::read_all_metadata(self)?
            .into_iter()
            .filter_map(|meta| matches_kind(kind, meta.kind).then(|| meta.summary()))
            .collect())
    }

    /// Searches metadata and current Text payloads without reading revision snapshots.
    ///
    /// # Errors
    /// Returns an error when storage cannot be read.
    pub fn search(&self, query: &str) -> Result<Vec<ArtifactSummary>, ArtifactError> {
        let query = query.to_lowercase();
        let _guard = lock_artifacts();
        let summaries = layout::read_all_metadata(self)?
            .into_iter()
            .map(|meta| matches_query(self, &meta, &query).map(|matched| (matched, meta)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(summaries
            .into_iter()
            .filter_map(|(matched, meta)| matched.then(|| meta.summary()))
            .collect())
    }

    /// Returns the recent bounded revision index without loading snapshot files.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn revisions(&self, id: &ArtifactId) -> Result<Vec<Revision>, ArtifactError> {
        let _guard = lock_artifacts();
        Ok(layout::read_meta(self, id)?.history())
    }

    fn rename_text_metadata(
        &self,
        id: &ArtifactId,
        expected_revision: u64,
        title: String,
    ) -> Result<Artifact, ArtifactError> {
        if title.trim().is_empty() {
            return Err(ArtifactError::Invalid("The title is empty.".into()));
        }
        let _guard = lock_artifacts();
        let mut meta = layout::read_meta(self, id)?;
        if meta.revision != expected_revision {
            return Err(ArtifactError::Conflict {
                expected: expected_revision,
                current: meta.revision,
            });
        }
        meta.title = title;
        meta.updated_at = now();
        layout::write_meta(self, id, &meta)?;
        layout::read_artifact(self, id)
    }
}

fn remove_legacy_file(store: &ArtifactStore) -> Result<(), ArtifactError> {
    if layout::legacy_path(store).exists() {
        fs::remove_file(layout::legacy_path(store))?;
    }
    Ok(())
}

fn matches_kind(kind: Option<ArtifactKind>, actual: ArtifactKind) -> bool {
    kind.is_none_or(|wanted| wanted == actual)
}

fn matches_query(
    store: &ArtifactStore,
    meta: &layout::ArtifactMeta,
    query: &str,
) -> Result<bool, ArtifactError> {
    if meta.title.to_lowercase().contains(query)
        || meta.description.to_lowercase().contains(query)
        || meta
            .tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(query))
    {
        return Ok(true);
    }
    if meta.kind != ArtifactKind::Text {
        return Ok(false);
    }
    Ok(matches!(
        layout::read_payload(store, &meta.id)?,
        ArtifactPayload::Text(payload) if payload.text.to_lowercase().contains(query)
    ))
}

fn lock_artifacts() -> std::sync::MutexGuard<'static, ()> {
    ARTIFACT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(super) fn payload_digest(payload: &ArtifactPayload) -> Result<String, ArtifactError> {
    let bytes = serde_json::to_vec(payload)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

pub(super) fn revision_for(
    number: u64,
    updated_at: u64,
    payload: &ArtifactPayload,
    author: String,
    note: Option<String>,
) -> Result<Revision, ArtifactError> {
    Ok(Revision {
        number,
        updated_at,
        digest: payload_digest(payload)?,
        snapshot: String::new(),
        author,
        note,
    })
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "store_commit_tests.rs"]
mod commit_tests;
