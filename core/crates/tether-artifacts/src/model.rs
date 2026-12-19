use serde::{Deserialize, Serialize};
use ulid::Ulid;

use crate::error::ArtifactError;
use crate::payload::ArtifactPayload;

/// Stable local artifact identifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArtifactId(String);
impl ArtifactId {
    /// Generates a new identifier.
    #[must_use]
    pub fn new() -> Self {
        Self(Ulid::generate().to_string())
    }
    /// Returns the identifier text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /// Parses an identifier from the platform boundary.
    ///
    /// # Errors
    /// Returns an error when the ID is malformed.
    pub fn parse(value: &str) -> Result<Self, ArtifactError> {
        if value.len() != 26 || !value.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ArtifactError::Invalid("invalid artifact id".into()));
        }
        Ok(Self(value.to_owned()))
    }
}
impl Default for ArtifactId {
    fn default() -> Self {
        Self::new()
    }
}
impl std::fmt::Display for ArtifactId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The supported artifact families.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactKind {
    /// Rich text document.
    Docs,
    /// Presentation deck.
    Slides,
    /// Workbook.
    Sheets,
    /// Visual canvas.
    Design,
    /// Local dataset and views.
    Data,
    /// Agent-created text artifact.
    Text,
}

/// User-visible title, provenance, and optional description.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    /// Library title.
    pub title: String,
    /// Optional summary.
    #[serde(default)]
    pub description: String,
    /// Searchable labels.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional external source.
    #[serde(default)]
    pub source: Option<SourceLink>,
    /// Project that produced the artifact, when present.
    #[serde(default)]
    pub source_project_id: Option<String>,
    /// Session that proposed the artifact, when present.
    #[serde(default)]
    pub source_session_id: Option<String>,
}

/// A user-visible link back to source material.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLink {
    /// Source URL.
    pub url: String,
    /// Optional display text.
    #[serde(default)]
    pub label: Option<String>,
}

/// One saved local artifact with revision history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    /// Stable artifact ID.
    pub id: ArtifactId,
    /// Editor type.
    pub kind: ArtifactKind,
    /// User metadata and provenance.
    pub metadata: Metadata,
    /// Typed editor payload.
    pub payload: ArtifactPayload,
    /// Current optimistic revision.
    pub revision: u64,
    /// Creation time in Unix seconds.
    pub created_at: u64,
    /// Last save time in Unix seconds.
    pub updated_at: u64,
    /// Recent bounded revision metadata.
    ///
    /// Store-loaded entries leave `Revision::snapshot` empty so reading an artifact does not load
    /// every historical body. Text callers use `ArtifactStore::text_at_revision` for one snapshot.
    #[serde(default)]
    pub history: Vec<Revision>,
}
/// Compact library listing row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactSummary {
    /// Stable artifact ID.
    pub id: ArtifactId,
    /// Editor type.
    pub kind: ArtifactKind,
    /// Display title.
    pub title: String,
    /// Current revision.
    pub revision: u64,
    /// Last save time in Unix seconds.
    pub updated_at: u64,
    /// Text format for a Text artifact, or none for editor artifacts.
    pub format: Option<crate::payload::TextFormat>,
}
/// Indexed metadata for a saved revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    /// Monotonic revision number.
    pub number: u64,
    /// Save time in Unix seconds.
    pub updated_at: u64,
    /// BLAKE3 payload digest.
    pub digest: String,
    /// Encoded payload when supplied by an in-memory caller; store-loaded values are empty.
    #[serde(default)]
    pub snapshot: String,
    /// Actor that saved this revision.
    #[serde(default)]
    pub author: String,
    /// Optional reason for the save.
    #[serde(default)]
    pub note: Option<String>,
}

/// A compact view of a saved Text revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextVersion {
    /// Revision number.
    pub number: u64,
    /// Actor that saved the revision.
    pub author: String,
    /// Optional reason for the save.
    pub note: Option<String>,
    /// Save time in Unix seconds.
    pub saved_at: u64,
    /// UTF-8 byte size of the text snapshot.
    pub bytes: u64,
}
