use std::io;

use thiserror::Error;

/// An artifact operation or export failed.
#[derive(Debug, Error)]
pub enum ArtifactError {
    /// No artifact has the requested ID.
    #[error("artifact not found: {0}")]
    NotFound(String),
    /// The input violates the artifact schema.
    #[error("invalid artifact: {0}")]
    Invalid(String),
    /// A payload exceeds the per-artifact size limit.
    #[error("artifact is too large ({actual} bytes; maximum is {maximum})")]
    Oversize {
        /// Encoded payload size.
        actual: usize,
        /// Maximum allowed size.
        maximum: usize,
    },
    /// Another edit advanced the revision.
    #[error("revision conflict: expected {expected}, current {current}")]
    Conflict {
        /// Revision supplied by the editor.
        expected: u64,
        /// Current saved revision.
        current: u64,
    },
    /// Local file operation failed.
    #[error("storage error: {0}")]
    Io(#[from] io::Error),
    /// Saved JSON could not be encoded or decoded.
    #[error("storage encoding error: {0}")]
    Json(#[from] serde_json::Error),
    /// The saved library was written by a newer build than this one.
    #[error(
        "saved library uses schema version {found}; this build reads up to version {supported}"
    )]
    UnsupportedSchema {
        /// Schema version written in the saved file.
        found: u32,
        /// Newest schema version this build reads.
        supported: u32,
    },
}
