use std::fs;
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, params_from_iter};
use tether_store::{Store, project_dir};
use tether_workspace::archive::{CreateOptions, create_zip, extract_zip};

use super::backup_chat::{chat_workspace_id, has_kind_column};
use super::backup_restore_support::{map_backup_error, map_io, unavailable};
use super::{
    BackupPreviewView, BackupProjectView, BackupRuntimeError, BlobInput, FolderInput, ProjectInput,
};

pub(super) fn inspect_at(
    path: &Path,
    work: &Path,
    passphrase: Option<&str>,
) -> Result<BackupPreviewView, BackupRuntimeError> {
    let summary = tether_backup::read::verify(path, work, passphrase)
        .map_err(|error| map_backup_error(&error))?;
    ensure_supported_schema(summary.manifest.schema_version)?;
    let extracted = work.join("preview");
    fs::create_dir(&extracted).map_err(|error| map_io(&error))?;
    tether_backup::read::extract(path, work, passphrase, &extracted, None)
        .map_err(|error| map_backup_error(&error))?;
    let details = database_details(&extracted.join("db/tether.db"))?;
    let chat = chat_workspace_id(&extracted.join("db/tether.db"))?;
    Ok(BackupPreviewView {
        created_at_ms: summary.manifest.created_at_ms,
        app_version: summary.manifest.app_version,
        schema_version: summary.manifest.schema_version,
        projects: summary
            .manifest
            .projects
            .into_iter()
            .filter(|project| Some(project.id.as_str()) != chat.as_deref())
            .map(|project| BackupProjectView {
                project_id: project.id,
                name: project.name,
                bytes: project.bytes,
            })
            .collect(),
        session_count: details.session_count,
        message_count: details.message_count,
        encrypted: summary.encrypted,
        missing_keys: details.missing_keys,
    })
}

pub(super) struct DatabaseDetails {
    pub(super) session_count: u64,
    pub(super) message_count: u64,
    pub(super) missing_keys: Vec<String>,
}

pub(super) fn database_details(path: &Path) -> Result<DatabaseDetails, BackupRuntimeError> {
    let connection = Connection::open(path).map_err(|_| unavailable())?;
    let session_count = count_rows(&connection, "sessions")?;
    let message_count = count_rows(&connection, "messages")?;
    let mut missing_keys = Vec::new();
    let mut statement = connection
        .prepare(
            "SELECT secret_ref FROM provider_configs WHERE secret_ref IS NOT NULL ORDER BY provider",
        )
        .map_err(|_| unavailable())?;
    let refs = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|_| unavailable())?;
    for value in refs {
        missing_keys.push(value.map_err(|_| unavailable())?);
    }
    let github: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'github_token_info'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| unavailable())?;
    if github != 0 {
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM github_token_info", [], |row| {
                row.get(0)
            })
            .map_err(|_| unavailable())?;
        if count > 0 {
            missing_keys.push("github-oauth".to_owned());
        }
    }
    missing_keys.sort();
    missing_keys.dedup();
    Ok(DatabaseDetails {
        session_count,
        message_count,
        missing_keys,
    })
}

fn count_rows(connection: &Connection, table: &str) -> Result<u64, BackupRuntimeError> {
    let count: i64 = connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .map_err(|_| unavailable())?;
    u64::try_from(count).map_err(|_| unavailable())
}

pub(super) fn selected_projects(
    database: &Path,
    data_root: &Path,
    selection: Option<&[String]>,
) -> Result<Vec<tether_store::ProjectRecord>, BackupRuntimeError> {
    let store = Store::open(database).map_err(|_| unavailable())?;
    let projects = store.list_projects().map_err(|_| unavailable())?;
    let Some(selection) = selection else {
        return Ok(projects);
    };
    let selected = projects
        .into_iter()
        .filter(|project| selection.iter().any(|id| id == project.id.as_str()))
        .collect::<Vec<_>>();
    if selected.len() != selection.len() {
        return Err(BackupRuntimeError::InvalidSelection);
    }
    for project in &selected {
        if !project_dir(&data_root.join("workspaces"), project).is_dir() {
            return Err(BackupRuntimeError::Io {
                detail: "project workspace is unavailable".to_owned(),
            });
        }
    }
    Ok(selected)
}

pub(super) fn project_inputs(
    projects: &[tether_store::ProjectRecord],
    data_root: &Path,
    work: &Path,
) -> Result<Vec<ProjectInput>, BackupRuntimeError> {
    projects
        .iter()
        .map(|project| {
            let zip = work.join(format!("project-{}.zip", project.id));
            create_zip(
                project_dir(&data_root.join("workspaces"), project),
                &zip,
                &CreateOptions::default(),
                &|| false,
            )
            .map_err(|_| unavailable())?;
            Ok(ProjectInput {
                id: project.id.to_string(),
                name: project.name.clone(),
                zip,
            })
        })
        .collect()
}

pub(super) fn backup_folders(data_root: &Path) -> Result<Vec<FolderInput>, BackupRuntimeError> {
    let mut folders = Vec::new();
    for name in ["memory", "skills", "artifacts"] {
        let path = data_root.join(name);
        if name == "artifacts" && !path.exists() {
            continue;
        }
        fs::create_dir_all(&path).map_err(|error| map_io(&error))?;
        folders.push(FolderInput {
            zip_prefix: name.to_owned(),
            path,
            skip_top_level: if name == "skills" {
                vec![".quarantine".to_owned()]
            } else {
                Vec::new()
            },
        });
    }
    Ok(folders)
}

pub(super) fn blob_inputs(data_root: &Path) -> Result<Vec<BlobInput>, BackupRuntimeError> {
    let root = data_root.join("blobs");
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut blobs = Vec::new();
    for prefix in fs::read_dir(root).map_err(|error| map_io(&error))? {
        let prefix = prefix.map_err(|error| map_io(&error))?;
        if !prefix.file_type().map_err(|error| map_io(&error))?.is_dir() {
            continue;
        }
        blobs.extend(blob_entries(&prefix.path())?);
    }
    Ok(blobs)
}

fn blob_entries(prefix: &Path) -> Result<Vec<BlobInput>, BackupRuntimeError> {
    let mut blobs = Vec::new();
    for entry in fs::read_dir(prefix).map_err(|error| map_io(&error))? {
        let entry = entry.map_err(|error| map_io(&error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            blobs.push(BlobInput {
                hash: name,
                path: entry.path(),
            });
        }
    }
    Ok(blobs)
}

pub(super) fn snapshot_database(
    source: &Path,
    destination: &Path,
) -> Result<(), BackupRuntimeError> {
    let connection = Connection::open(source).map_err(|_| unavailable())?;
    connection
        .execute("VACUUM INTO ?1", [destination.to_string_lossy().as_ref()])
        .map_err(|_| unavailable())?;
    Ok(())
}

/// Keeps the chat workspace in a selection. Its sessions and folder are not chosen by the user.
pub(super) fn filter_database(
    path: &Path,
    selection: Option<&[String]>,
    drop_history: bool,
) -> Result<(), BackupRuntimeError> {
    let connection = Connection::open(path).map_err(|_| unavailable())?;
    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(|_| unavailable())?;
    let has_kind = has_kind_column(&connection)?;
    let (user_only, chat_ids) = if has_kind {
        (
            "kind = 'project'",
            "SELECT id FROM projects WHERE kind = 'chat'",
        )
    } else {
        ("1 = 1", "SELECT id FROM projects WHERE 0")
    };
    if let Some(selection) = selection {
        delete_unselected(&connection, selection, user_only, chat_ids)?;
    }
    if drop_history {
        connection
            .execute("DELETE FROM sessions", [])
            .map_err(|_| unavailable())?;
        if has_kind {
            // The chat workspace has no sessions left, so its row and folder go too.
            connection
                .execute("DELETE FROM projects WHERE kind = 'chat'", [])
                .map_err(|_| unavailable())?;
        }
    }
    connection
        .execute("UPDATE projects SET root = NULL", [])
        .map_err(|_| unavailable())?;
    Ok(())
}

/// Deletes the user projects and their usage rows that are not in `selection`. The chat workspace
/// and its usage stay.
fn delete_unselected(
    connection: &Connection,
    selection: &[String],
    user_only: &str,
    chat_ids: &str,
) -> Result<(), BackupRuntimeError> {
    if selection.is_empty() {
        connection
            .execute(&format!("DELETE FROM projects WHERE {user_only}"), [])
            .map_err(|_| unavailable())?;
        connection
            .execute(
                &format!("DELETE FROM usage_daily WHERE project_id NOT IN ({chat_ids})"),
                [],
            )
            .map_err(|_| unavailable())?;
        return Ok(());
    }
    let marks = std::iter::repeat_n("?", selection.len())
        .collect::<Vec<_>>()
        .join(",");
    connection
        .execute(
            &format!("DELETE FROM projects WHERE {user_only} AND id NOT IN ({marks})"),
            params_from_iter(selection.iter()),
        )
        .map_err(|_| unavailable())?;
    connection
        .execute(
            &format!(
                "DELETE FROM usage_daily WHERE project_id NOT IN ({marks}) AND project_id NOT IN ({chat_ids})"
            ),
            params_from_iter(selection.iter()),
        )
        .map_err(|_| unavailable())?;
    Ok(())
}

pub(super) fn extract_projects(
    staging: &Path,
    selection: Option<&[String]>,
) -> Result<(), BackupRuntimeError> {
    let database = Connection::open(staging.join("db/tether.db")).map_err(|_| unavailable())?;
    let mut query = database
        .prepare("SELECT id, path FROM projects ORDER BY id")
        .map_err(|_| unavailable())?;
    let projects = query
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|_| unavailable())?;
    for project in projects {
        let (id, path) = project.map_err(|_| unavailable())?;
        if selection.is_some_and(|ids| !ids.iter().any(|candidate| candidate == &id)) {
            continue;
        }
        let archive = staging.join("projects").join(format!("{id}.zip"));
        let destination = project_destination(staging, &path)?;
        fs::create_dir_all(&destination).map_err(|error| map_io(&error))?;
        extract_zip(
            &archive,
            &destination,
            &crate::archive::extract_limits(),
            &|| false,
            false,
        )
        .map_err(|_| BackupRuntimeError::Corrupt)?;
    }
    Ok(())
}

fn project_destination(staging: &Path, relative: &str) -> Result<PathBuf, BackupRuntimeError> {
    let path = Path::new(relative);
    let valid_segments = relative
        .split('/')
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..");
    let invalid_byte = relative
        .bytes()
        .any(|byte| matches!(byte, b'\\' | b'\0' | b':'));
    if !valid_segments
        || invalid_byte
        || !path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(BackupRuntimeError::Corrupt);
    }
    Ok(staging.join("workspaces").join(path))
}

pub(crate) fn ensure_supported_schema(found: u32) -> Result<(), BackupRuntimeError> {
    let supported = Store::open_in_memory()
        .map_err(|_| unavailable())?
        .schema_version()
        .map_err(|_| unavailable())?;
    if found > supported {
        Err(BackupRuntimeError::UnsupportedSchema { found, supported })
    } else {
        Ok(())
    }
}

pub(super) fn validate_restore_selection(
    preview: &BackupPreviewView,
    selection: Option<&[String]>,
) -> Result<(), BackupRuntimeError> {
    let Some(selection) = selection else {
        return Ok(());
    };
    if selection.iter().all(|id| {
        preview
            .projects
            .iter()
            .any(|project| project.project_id == *id)
    }) {
        Ok(())
    } else {
        Err(BackupRuntimeError::InvalidSelection)
    }
}
