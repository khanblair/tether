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
    lock: Mutex<()>,
}
impl ArtifactStore {
    /// Opens or creates the library below an app-private root.
    ///
    /// # Errors
    /// Returns an error when the directory or saved data is unavailable.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ArtifactError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let s = Self {
            root,
            lock: Mutex::new(()),
        };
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
        fs::write(&tmp, serde_json::to_vec_pretty(&db)?)?;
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
        if payload.kind() != kind {
            return Err(ArtifactError::Invalid("kind does not match payload".into()));
        }
        payload.validate()?;
        if metadata.title.trim().is_empty() {
            return Err(ArtifactError::Invalid("title is required".into()));
        }
        let _g = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = now();
        let a = Artifact {
            id: ArtifactId::new(),
            kind,
            metadata,
            payload,
            revision: 1,
            created_at: now,
            updated_at: now,
            history: Vec::new(),
        };
        let mut a = a;
        a.history.push(revision_for(1, now, &a.payload));
        let mut db = self.read()?;
        db.artifacts.push(a.clone());
        self.write(&db.artifacts)?;
        Ok(a)
    }
    /// Loads one saved artifact.
    ///
    /// # Errors
    /// Returns an error for an unknown ID or storage failure.
    pub fn get(&self, id: &ArtifactId) -> Result<Artifact, ArtifactError> {
        let _g = self
            .lock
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
        payload.validate()?;
        if metadata.title.trim().is_empty() {
            return Err(ArtifactError::Invalid("title is required".into()));
        }
        let _g = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut db = self.read()?;
        let a = db
            .artifacts
            .iter_mut()
            .find(|a| &a.id == id)
            .ok_or_else(|| ArtifactError::NotFound(id.to_string()))?;
        if a.revision != expected_revision {
            return Err(ArtifactError::Conflict {
                expected: expected_revision,
                current: a.revision,
            });
        }
        if a.kind != payload.kind() {
            return Err(ArtifactError::Invalid("kind cannot change".into()));
        }
        a.metadata = metadata;
        a.payload = payload;
        a.revision += 1;
        a.updated_at = now();
        let rev = revision_for(a.revision, a.updated_at, &a.payload);
        a.history.push(rev);
        if a.history.len() > MAX_REVISIONS {
            a.history.drain(..a.history.len() - MAX_REVISIONS);
        }
        let out = a.clone();
        self.write(&db.artifacts)?;
        Ok(out)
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
        let mut a = self.get(id)?;
        a.metadata.title = title.into();
        self.save(id, expected_revision, a.metadata, a.payload)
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
        let _g = self
            .lock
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
        let _g = self
            .lock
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
        let _g = self
            .lock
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
}
fn summary(a: Artifact) -> ArtifactSummary {
    ArtifactSummary {
        id: a.id,
        kind: a.kind,
        title: a.metadata.title,
        revision: a.revision,
        updated_at: a.updated_at,
    }
}
fn digest(p: &ArtifactPayload) -> String {
    blake3::hash(&serde_json::to_vec(p).unwrap_or_default())
        .to_hex()
        .to_string()
}
fn revision_for(number: u64, updated_at: u64, payload: &ArtifactPayload) -> Revision {
    Revision {
        number,
        updated_at,
        digest: digest(payload),
        snapshot: serde_json::to_string(payload).unwrap_or_default(),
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
