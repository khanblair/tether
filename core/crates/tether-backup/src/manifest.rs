//! Backup manifest data and validation.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::BackupError;

/// The current backup manifest format.
pub const FORMAT: u32 = 1;

/// The path of the manifest inside a backup zip.
pub const MANIFEST_PATH: &str = "tether-backup.json";

const MAX_FILES: usize = 100_000;
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;
const SAFE_ROOTS: [&str; 6] = [
    "db/",
    "memory/",
    "skills/",
    "artifacts/",
    "projects/",
    "blobs/",
];

/// Describes all data stored in a backup.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackupManifest {
    /// The manifest format number.
    pub format: u32,
    /// The app version that wrote the backup.
    pub app_version: String,
    /// The app database schema version.
    pub schema_version: u32,
    /// The creation time in Unix milliseconds.
    pub created_at_ms: i64,
    /// Whether checkpoint data is included.
    pub includes_checkpoints: bool,
    /// Files stored in the backup.
    pub files: Vec<BackupFile>,
    /// Projects stored in the backup.
    pub projects: Vec<BackupProject>,
}

/// Describes one file stored in a backup.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackupFile {
    /// The relative zip path.
    pub path: String,
    /// The file size in bytes.
    pub bytes: u64,
    /// The lowercase SHA-256 digest.
    pub sha256: String,
}

/// Describes one project archive stored in a backup.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackupProject {
    /// The project identifier.
    pub id: String,
    /// The project display name.
    pub name: String,
    /// The project's zip path.
    pub file: String,
    /// The project archive size in bytes.
    pub bytes: u64,
    /// The lowercase SHA-256 digest of the project archive.
    pub sha256: String,
}

impl BackupManifest {
    /// Validates the format, paths, hashes, and project references.
    ///
    /// # Errors
    ///
    /// Returns [`BackupError::InvalidManifest`] when any manifest field is invalid.
    pub fn validate(&self) -> Result<(), BackupError> {
        if self.format != FORMAT {
            return invalid("unsupported manifest format");
        }
        if self.files.len() > MAX_FILES {
            return invalid("too many files");
        }

        let mut paths = HashSet::with_capacity(self.files.len());
        for file in &self.files {
            validate_file(file)?;
            insert_path(&mut paths, &file.path, "duplicate file path")?;
        }

        let mut project_paths = HashSet::with_capacity(self.projects.len());
        for project in &self.projects {
            validate_project(project, &paths)?;
            insert_path(&mut project_paths, &project.file, "duplicate project path")?;
        }
        Ok(())
    }

    /// Serializes a validated manifest to JSON.
    ///
    /// # Errors
    ///
    /// Returns [`BackupError::InvalidManifest`] when validation or JSON serialization fails.
    pub fn to_json(&self) -> Result<String, BackupError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|error| BackupError::InvalidManifest {
            detail: error.to_string(),
        })
    }

    /// Parses and validates a manifest JSON document.
    ///
    /// # Errors
    ///
    /// Returns [`BackupError::InvalidManifest`] when the JSON is too large, cannot be parsed, or
    /// fails validation.
    pub fn from_json(text: &str) -> Result<Self, BackupError> {
        if text.len() > MAX_JSON_BYTES {
            return Err(invalid_error("manifest JSON is too large"));
        }
        let manifest: Self =
            serde_json::from_str(text).map_err(|error| BackupError::InvalidManifest {
                detail: error.to_string(),
            })?;
        manifest.validate()?;
        Ok(manifest)
    }
}

/// Returns whether a path is safe for extraction under the backup root.
#[must_use]
pub fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains("..")
        && !path.contains('\\')
        && !path.contains('\0')
        && !has_drive_letter(path)
        && !path.ends_with('/')
        && SAFE_ROOTS.iter().any(|root| path.starts_with(root))
}

fn validate_file(file: &BackupFile) -> Result<(), BackupError> {
    if !is_safe_relative_path(&file.path) {
        return invalid("unsafe file path");
    }
    validate_hash(&file.sha256)
}

fn insert_path<'a>(
    paths: &mut HashSet<&'a str>,
    path: &'a str,
    detail: &str,
) -> Result<(), BackupError> {
    if paths.insert(path) {
        Ok(())
    } else {
        invalid(detail)
    }
}

fn validate_project(project: &BackupProject, paths: &HashSet<&str>) -> Result<(), BackupError> {
    if !is_safe_relative_path(&project.file) {
        return invalid("unsafe project path");
    }
    if !paths.contains(project.file.as_str()) {
        return invalid("project file is not listed");
    }
    if project.id.is_empty()
        || project
            .id
            .bytes()
            .any(|byte| !(byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))
    {
        return invalid("invalid project id");
    }
    validate_hash(&project.sha256)
}

fn validate_hash(hash: &str) -> Result<(), BackupError> {
    if hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        invalid("SHA-256 must be 64 lowercase hex characters")
    }
}

fn has_drive_letter(path: &str) -> bool {
    let bytes = path.as_bytes();
    matches!(bytes, [first, b':', ..] if first.is_ascii_alphabetic())
}

fn invalid(detail: impl Into<String>) -> Result<(), BackupError> {
    Err(invalid_error(detail))
}

fn invalid_error(detail: impl Into<String>) -> BackupError {
    BackupError::InvalidManifest {
        detail: detail.into(),
    }
}
