//! The chat workspace in a backup: which project row it is, and how its folder is archived and
//! restored. Databases from before the project kind column have no chat workspace.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use tether_store::{ProjectRecord, Store, project_dir};
use tether_types::ProjectId;

use super::BackupRuntimeError;
use super::backup_restore_support::{map_io, unavailable};

/// Returns the id of the chat workspace in a database file, or `None` when it has none. A database
/// from before the project kind column has no chat workspace.
pub(super) fn chat_workspace_id(database: &Path) -> Result<Option<String>, BackupRuntimeError> {
    let connection = Connection::open(database).map_err(|_| unavailable())?;
    if !has_kind_column(&connection)? {
        return Ok(None);
    }
    connection
        .query_row("SELECT id FROM projects WHERE kind = 'chat'", [], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .map_err(|_| unavailable())
}

pub(super) fn has_kind_column(connection: &Connection) -> Result<bool, BackupRuntimeError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('projects') WHERE name = 'kind'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| unavailable())?;
    Ok(count > 0)
}

/// Returns the chat workspace of the live database, with its folder created, for a backup that
/// includes history. Returns `None` when there is no chat workspace.
pub(super) fn live_chat_workspace(
    database: &Path,
    data_root: &Path,
) -> Result<Option<ProjectRecord>, BackupRuntimeError> {
    let Some(id) = chat_workspace_id(database)? else {
        return Ok(None);
    };
    let project = Store::open(database)
        .map_err(|_| unavailable())?
        .load_project(&ProjectId::new(id))
        .map_err(|_| unavailable())?
        .ok_or_else(unavailable)?;
    fs::create_dir_all(project_dir(&data_root.join("workspaces"), &project))
        .map_err(|error| map_io(&error))?;
    Ok(Some(project))
}

/// Adds the chat workspace to a restore selection, so its folder is extracted whatever the user
/// picked. Returns `None` when the selection is `None`, which extracts everything.
pub(super) fn with_chat_workspace(
    selection: Option<&[String]>,
    chat: Option<&str>,
) -> Option<Vec<String>> {
    let selection = selection?;
    let mut ids = selection.to_vec();
    if let Some(chat) = chat
        && !ids.iter().any(|id| id == chat)
    {
        ids.push(chat.to_owned());
    }
    Some(ids)
}

/// The projects to extract from a backup: the selection plus its chat workspace, read from the
/// backup database that `inspect_at` extracted into `work`.
pub(super) fn extract_selection_for(
    work: &Path,
    selection: Option<&[String]>,
) -> Result<Option<Vec<String>>, BackupRuntimeError> {
    let chat = chat_workspace_id(&work.join("preview").join("db/tether.db"))?;
    Ok(with_chat_workspace(selection, chat.as_deref()))
}
