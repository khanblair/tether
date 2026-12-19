//! Project rows and workspace directory names.

use rusqlite::{OptionalExtension, Row, params};
use std::path::{Path, PathBuf};
use tether_types::{ModelRef, PermissionMode, ProjectId, Provider};
use ulid::Ulid;

use crate::chat_workspace::ProjectKind;
use crate::{Store, StoreError};

const PROJECT_COLUMNS: &str = "SELECT p.id, p.name, p.path, p.root, p.created_at,
    COALESCE(MAX(s.updated_at), p.created_at), COUNT(s.id),
    p.default_provider, p.default_model_id, p.default_mode,
    p.archived_at, p.archive_name, p.archive_sha256, p.archive_bytes, p.pinned, p.kind
    FROM projects p LEFT JOIN sessions s ON s.project_id = p.id AND s.archived = 0 AND s.origin = 'user'";

/// A saved project and its current session activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRecord {
    /// Project id.
    pub id: ProjectId,
    /// Trimmed display name.
    pub name: String,
    /// Directory name relative to the project's root.
    pub path: String,
    /// Absolute project root, or the private default root when absent.
    pub root: Option<String>,
    /// Creation time in Unix milliseconds.
    pub created_at: i64,
    /// Newest session update time, or creation time when empty.
    pub last_activity_at: i64,
    /// Number of saved sessions.
    pub session_count: u32,
    /// Default provider for new sessions, when a model is saved.
    pub default_provider: Option<Provider>,
    /// Default model id for new sessions, when a model is saved.
    pub default_model_id: Option<String>,
    /// Default permission mode for new sessions.
    pub default_mode: Option<PermissionMode>,
    /// Archive metadata when the project files are archived.
    pub archive: Option<ProjectArchive>,
    /// Whether the project is pinned.
    pub pinned: bool,
    /// Whether this is a user project or the hidden chat workspace.
    pub kind: ProjectKind,
}

/// Saved metadata for an archived project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectArchive {
    /// Time when the project was archived, in Unix milliseconds.
    pub archived_at_ms: i64,
    /// Name shown for the saved archive file.
    pub name: String,
    /// SHA-256 of the saved archive, or none for metadata-only archives.
    pub sha256: Option<String>,
    /// Size of the saved archive file in bytes.
    pub bytes: u64,
}

/// Optional project settings to apply when a new session starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDefaults {
    /// Saved model reference, if set.
    pub model: Option<ModelRef>,
    /// Saved permission mode, if set.
    pub mode: Option<PermissionMode>,
}

type ProjectRow = (
    String,
    String,
    String,
    Option<String>,
    i64,
    i64,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<i64>,
    bool,
    String,
);

impl Store {
    /// Reads the saved root used for new projects.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the setting.
    pub fn new_project_root(&self) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = 'new_project_root'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    /// Saves or clears the root used for new projects.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot write the setting.
    pub fn set_new_project_root(&self, root: Option<&str>) -> Result<(), StoreError> {
        match root {
            Some(root) => {
                self.conn.execute(
                    "INSERT INTO app_settings (key, value) VALUES ('new_project_root', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [root],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM app_settings WHERE key = 'new_project_root'",
                    [],
                )?;
            }
        }
        Ok(())
    }

    /// Creates a project with a unique, safe workspace directory name.
    ///
    /// # Errors
    /// Returns an error for an invalid name or a database failure.
    pub fn create_project(&mut self, name: &str, now_ms: i64) -> Result<ProjectRecord, StoreError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(StoreError::InvalidProjectName);
        }
        let id = ProjectId::new(Ulid::generate().to_string());
        let path = project_path(name, &id);
        let root = self.new_project_root()?;
        self.conn.execute(
            "INSERT INTO projects (id, name, path, root, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id.as_str(), name, path, root, now_ms],
        )?;
        Ok(ProjectRecord {
            id,
            name: name.into(),
            path,
            root,
            created_at: now_ms,
            last_activity_at: now_ms,
            session_count: 0,
            default_provider: None,
            default_model_id: None,
            default_mode: None,
            archive: None,
            pinned: false,
            kind: ProjectKind::Project,
        })
    }

    /// Lists projects by newest session activity, with id descending for ties.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read or a count overflows.
    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>, StoreError> {
        let sql = format!(
            "{PROJECT_COLUMNS} WHERE p.kind = 'project' GROUP BY p.id ORDER BY 6 DESC, p.id DESC"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map([], project_row)?;
        rows.map(|row| row.map_err(StoreError::from).and_then(decode_project))
            .collect()
    }

    /// Loads a project by id, or `None` when absent.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read or a count overflows.
    pub fn load_project(&self, id: &ProjectId) -> Result<Option<ProjectRecord>, StoreError> {
        let sql = format!("{PROJECT_COLUMNS} WHERE p.id = ?1 GROUP BY p.id");
        self.conn
            .query_row(&sql, [id.as_str()], project_row)
            .optional()?
            .map(decode_project)
            .transpose()
    }

    /// Saves a project's model and permission defaults. A missing model clears both model columns.
    ///
    /// # Errors
    /// Returns an error when the project is absent or SQLite cannot update it.
    pub fn set_project_defaults(
        &self,
        id: &ProjectId,
        model: Option<ModelRef>,
        mode: Option<PermissionMode>,
    ) -> Result<(), StoreError> {
        if mode == Some(PermissionMode::Bypass) {
            return Err(StoreError::BypassNeedsConfirmation);
        }
        let (provider, model_id) = model.map_or((None, None), |value| {
            (Some(value.provider), Some(value.model_id))
        });
        crate::chat_workspace::refuse_chat_workspace(&self.conn, id)?;
        let changed = self.conn.execute(
            "UPDATE projects SET default_provider = ?2, default_model_id = ?3, default_mode = ?4 WHERE id = ?1",
            params![
                id.as_str(),
                provider.map(Provider::as_str),
                model_id.as_deref(),
                mode.map(PermissionMode::as_str),
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingProject);
        }
        Ok(())
    }

    /// Reads the defaults for a new session without changing `create_session`.
    ///
    /// # Errors
    /// Returns an error when the project is absent or its row cannot be read.
    pub fn session_defaults(&self, id: &ProjectId) -> Result<ProjectDefaults, StoreError> {
        let project = self.load_project(id)?.ok_or(StoreError::MissingProject)?;
        let model = project
            .default_provider
            .zip(project.default_model_id)
            .map(|(provider, model_id)| ModelRef { provider, model_id });
        Ok(ProjectDefaults {
            model,
            mode: project.default_mode,
        })
    }

    /// Saves the archive metadata for a project.
    ///
    /// # Errors
    /// Returns `MissingProject` for an unknown id, or a database or counter error.
    #[expect(
        clippy::too_many_arguments,
        reason = "The store API matches the archive metadata contract"
    )]
    pub fn mark_project_archived(
        &mut self,
        id: &ProjectId,
        archived_at_ms: i64,
        name: &str,
        sha256: &str,
        bytes: u64,
    ) -> Result<(), StoreError> {
        crate::chat_workspace::refuse_chat_workspace(&self.conn, id)?;
        let bytes = i64::try_from(bytes).map_err(|_| StoreError::SessionCounterOverflow)?;
        let changed = self.conn.execute(
            "UPDATE projects SET archived_at = ?2, archive_name = ?3,
             archive_sha256 = ?4, archive_bytes = ?5 WHERE id = ?1",
            params![id.as_str(), archived_at_ms, name, sha256, bytes],
        )?;
        (changed == 1)
            .then_some(())
            .ok_or(StoreError::MissingProject)
    }

    /// Clears the archive metadata for a project.
    ///
    /// # Errors
    /// Returns `MissingProject` for an unknown id, or a database error.
    pub fn clear_project_archive(&self, id: &ProjectId) -> Result<(), StoreError> {
        crate::chat_workspace::refuse_chat_workspace(&self.conn, id)?;
        let changed = self.conn.execute(
            "UPDATE projects SET archived_at = NULL, archive_name = NULL,
             archive_sha256 = NULL, archive_bytes = NULL WHERE id = ?1",
            [id.as_str()],
        )?;
        (changed == 1)
            .then_some(())
            .ok_or(StoreError::MissingProject)
    }

    /// Removes a project row after workspace creation fails.
    ///
    /// # Errors
    /// Returns an error when the database cannot remove the row.
    pub fn delete_project(&mut self, id: &ProjectId) -> Result<(), StoreError> {
        crate::chat_workspace::refuse_chat_workspace(&self.conn, id)?;
        self.conn
            .execute("DELETE FROM projects WHERE id = ?1", [id.as_str()])?;
        Ok(())
    }
}

fn project_row(row: &Row<'_>) -> rusqlite::Result<ProjectRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
        row.get(15)?,
    ))
}

fn decode_project(row: ProjectRow) -> Result<ProjectRecord, StoreError> {
    Ok(ProjectRecord {
        id: ProjectId::new(row.0),
        name: row.1,
        path: row.2,
        root: row.3,
        created_at: row.4,
        last_activity_at: row.5,
        session_count: u32::try_from(row.6).map_err(|_| StoreError::SessionCounterOverflow)?,
        default_provider: row
            .7
            .map(|value| crate::sessions::parse_enum("default_provider", value))
            .transpose()?,
        default_model_id: row.8,
        default_mode: row
            .9
            .map(|value| crate::sessions::parse_enum("default_mode", value))
            .transpose()?,
        archive: row
            .10
            .map(|archived_at_ms| -> Result<ProjectArchive, StoreError> {
                Ok(ProjectArchive {
                    archived_at_ms,
                    name: row.11.clone().unwrap_or_default(),
                    sha256: row.12.clone(),
                    bytes: u64::try_from(row.13.unwrap_or_default())
                        .map_err(|_| StoreError::SessionCounterOverflow)?,
                })
            })
            .transpose()?,
        pinned: row.14,
        kind: crate::sessions::parse_enum("kind", row.15)?,
    })
}

/// Resolves a saved project against the private default root.
#[must_use]
pub fn project_dir(default_root: &Path, project: &ProjectRecord) -> PathBuf {
    project
        .root
        .as_deref()
        .map_or_else(|| default_root.to_owned(), PathBuf::from)
        .join(&project.path)
}

fn project_path(name: &str, id: &ProjectId) -> String {
    let mut slug = String::new();
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' {
            slug.push(ch);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "project" } else { slug };
    let suffix = id
        .as_str()
        .get(id.as_str().len() - 8..)
        .unwrap_or(id.as_str());
    format!(
        "{}-{}",
        slug.chars().take(40).collect::<String>(),
        suffix.to_ascii_lowercase()
    )
}
