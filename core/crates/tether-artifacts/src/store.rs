use serde::{Deserialize, Serialize};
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
const FILE_NAME: &str = "artifacts.json";
/// Layout version written by this build. A saved file without a version is version 0.
const SCHEMA_VERSION: u32 = 1;

/// Saved library file.
#[derive(Deserialize)]
struct Database {
    #[serde(default)]
    schema_version: u32,
    artifacts: Vec<Artifact>,
}

/// Borrowed form of the saved library, so a write does not copy every artifact.
#[derive(Serialize)]
struct DatabaseRef<'a> {
    schema_version: u32,
    artifacts: &'a [Artifact],
}

/// Reads only the schema version, so a file from a newer build is refused
/// before its contents are parsed.
#[derive(Deserialize)]
struct SchemaHeader {
    #[serde(default)]
    schema_version: u32,
}

/// Parses saved library bytes after checking that this build can read them.
fn read_database(bytes: &[u8]) -> Result<Database, ArtifactError> {
    let header: SchemaHeader = serde_json::from_slice(bytes)?;
    if header.schema_version > SCHEMA_VERSION {
        return Err(ArtifactError::UnsupportedSchema {
            found: header.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(serde_json::from_slice(bytes)?)
}

/// App-private artifact library backed by an atomic JSON file.
pub struct ArtifactStore {
    root: PathBuf,
}

#[path = "store_text.rs"]
mod text;

static ARTIFACT_LOCK: Mutex<()> = Mutex::new(());

impl ArtifactStore {
    /// Opens or creates the library below an app-private root.
    ///
    /// # Errors
    /// Returns an error when the directory or saved data is unavailable.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ArtifactError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let s = Self { root };
        if !s.path().exists() {
            s.write(&[])?;
            return Ok(s);
        }
        let db = s.read()?;
        if db.schema_version < SCHEMA_VERSION {
            s.write(&db.artifacts)?;
        }
        Ok(s)
    }
    fn path(&self) -> PathBuf {
        self.root.join(FILE_NAME)
    }
    fn read(&self) -> Result<Database, ArtifactError> {
        read_database(&fs::read(self.path())?)
    }
    fn write(&self, artifacts: &[Artifact]) -> Result<(), ArtifactError> {
        let tmp = self.root.join("artifacts.json.tmp");
        let db = DatabaseRef {
            schema_version: SCHEMA_VERSION,
            artifacts,
        };
        fs::write(&tmp, serde_json::to_vec(&db)?)?;
        fs::rename(tmp, self.path())?;
        Ok(())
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
    /// Loads one saved artifact.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn get(&self, id: &ArtifactId) -> Result<Artifact, ArtifactError> {
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.read()?
            .artifacts
            .into_iter()
            .find(|a| &a.id == id)
            .ok_or_else(|| ArtifactError::NotFound(id.to_string()))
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
        let a = self.get(id)?;
        let mut m = a.metadata;
        if let Some(t) = title {
            m.title = t;
        } else {
            m.title = format!("{} copy", m.title);
        }
        self.create(a.kind, m, a.payload)
    }
    /// Deletes one saved artifact.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn delete(&self, id: &ArtifactId) -> Result<(), ArtifactError> {
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut db = self.read()?;
        let n = db.artifacts.len();
        db.artifacts.retain(|a| &a.id != id);
        if db.artifacts.len() == n {
            return Err(ArtifactError::NotFound(id.to_string()));
        }
        self.write(&db.artifacts)
    }
    /// Lists saved artifacts, optionally restricted to one kind.
    ///
    /// # Errors
    /// Returns an error when storage cannot be read.
    pub fn list(&self, kind: Option<ArtifactKind>) -> Result<Vec<ArtifactSummary>, ArtifactError> {
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(self
            .read()?
            .artifacts
            .into_iter()
            .filter(|a| kind.is_none_or(|k| k == a.kind))
            .map(summary)
            .collect())
    }
    /// Searches titles, descriptions, and tags.
    ///
    /// # Errors
    /// Returns an error when storage cannot be read.
    pub fn search(&self, query: &str) -> Result<Vec<ArtifactSummary>, ArtifactError> {
        let q = query.to_lowercase();
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(self
            .read()?
            .artifacts
            .into_iter()
            .filter(|a| {
                a.metadata.title.to_lowercase().contains(&q)
                    || a.metadata.description.to_lowercase().contains(&q)
                    || a.metadata
                        .tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(&q))
                    || matches!(&a.payload, ArtifactPayload::Text(payload) if payload.text.to_lowercase().contains(&q))
            })
            .map(summary)
            .collect())
    }
    /// Returns the recent bounded revision history.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn revisions(&self, id: &ArtifactId) -> Result<Vec<Revision>, ArtifactError> {
        let a = self.get(id)?;
        Ok(a.history)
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
        let _g = ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut db = self.read()?;
        let artifact = db
            .artifacts
            .iter_mut()
            .find(|artifact| &artifact.id == id)
            .ok_or_else(|| ArtifactError::NotFound(id.to_string()))?;
        if artifact.revision != expected_revision {
            return Err(ArtifactError::Conflict {
                expected: expected_revision,
                current: artifact.revision,
            });
        }
        artifact.metadata.title = title;
        artifact.updated_at = now();
        let output = artifact.clone();
        self.write(&db.artifacts)?;
        Ok(output)
    }
}
fn summary(a: Artifact) -> ArtifactSummary {
    ArtifactSummary {
        id: a.id,
        kind: a.kind,
        title: a.metadata.title,
        revision: a.revision,
        updated_at: a.updated_at,
        format: match a.payload {
            ArtifactPayload::Text(payload) => Some(payload.format),
            _ => None,
        },
    }
}
fn digest(p: &ArtifactPayload) -> String {
    blake3::hash(&serde_json::to_vec(p).unwrap_or_default())
        .to_hex()
        .to_string()
}
fn revision_for(
    number: u64,
    updated_at: u64,
    payload: &ArtifactPayload,
    author: String,
    note: Option<String>,
) -> Revision {
    Revision {
        number,
        updated_at,
        digest: digest(payload),
        snapshot: serde_json::to_string(payload).unwrap_or_default(),
        author,
        note,
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
