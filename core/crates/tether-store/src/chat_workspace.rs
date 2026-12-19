//! The hidden chat workspace: one project row of kind `chat` that holds every chat session.

use rusqlite::{Connection, OptionalExtension, params};
use std::str::FromStr;
use tether_types::{ModelRef, PermissionMode, ProjectId};
use ulid::Ulid;

use crate::{ProjectRecord, SessionRecord, Store, StoreError};

const CHAT_NAME: &str = "Chats";
const CHAT_PATH: &str = "chats";

/// Whether a project row is a user project or the hidden chat workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKind {
    /// A project the user can see and open.
    Project,
    /// The hidden workspace that holds every chat.
    Chat,
}

impl ProjectKind {
    /// Every kind, in the order of the schema's CHECK list.
    pub const ALL: [Self; 2] = [Self::Project, Self::Chat];

    /// The text form stored in `projects.kind`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Chat => "chat",
        }
    }
}

impl FromStr for ProjectKind {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or(())
    }
}

/// Refuses a change to the chat workspace. An unknown id passes, so the caller reports
/// `MissingProject` as before.
pub(crate) fn refuse_chat_workspace(conn: &Connection, id: &ProjectId) -> Result<(), StoreError> {
    let kind: Option<String> = conn
        .query_row(
            "SELECT kind FROM projects WHERE id = ?1",
            [id.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    if kind.as_deref() == Some(ProjectKind::Chat.as_str()) {
        return Err(StoreError::ChatWorkspaceProtected);
    }
    Ok(())
}

impl Store {
    /// Returns the hidden chat workspace, creating it the first time. Safe to call again.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read or write the project row.
    pub fn chat_workspace(&mut self, now_ms: i64) -> Result<ProjectRecord, StoreError> {
        let root = self.new_project_root()?;
        let id = ProjectId::new(Ulid::generate().to_string());
        self.conn.execute(
            "INSERT INTO projects (id, name, path, root, created_at, kind)
             VALUES (?1, ?2, ?3, ?4, ?5, 'chat')
             ON CONFLICT (kind) WHERE kind = 'chat' DO NOTHING",
            params![id.as_str(), CHAT_NAME, CHAT_PATH, root, now_ms],
        )?;
        let workspace = self
            .chat_workspace_id()?
            .ok_or(StoreError::MissingProject)?;
        self.load_project(&workspace)?
            .ok_or(StoreError::MissingProject)
    }

    /// Creates a chat session in the chat workspace, creating the workspace if needed.
    ///
    /// # Errors
    /// Returns `BypassNeedsConfirmation` for Bypass, or a database error.
    pub fn create_chat_session(
        &mut self,
        model: &ModelRef,
        mode: PermissionMode,
        now_ms: i64,
    ) -> Result<SessionRecord, StoreError> {
        if mode == PermissionMode::Bypass {
            return Err(StoreError::BypassNeedsConfirmation);
        }
        let workspace = self.chat_workspace(now_ms)?;
        self.create_session(&workspace.id, model, mode, now_ms)
    }

    /// Lists the chat sessions, newest activity first. Returns an empty list when no chat
    /// workspace exists yet, and never creates one.
    ///
    /// # Errors
    /// Returns an error if SQLite or a saved session row is invalid.
    pub fn list_chat_sessions(&self) -> Result<Vec<SessionRecord>, StoreError> {
        match self.chat_workspace_id()? {
            Some(workspace) => self.list_sessions(&workspace),
            None => Ok(Vec::new()),
        }
    }

    /// Lists the archived chat sessions, newest activity first. Never creates the workspace.
    ///
    /// # Errors
    /// Returns an error if SQLite or a saved session row is invalid.
    pub fn list_archived_chat_sessions(&self) -> Result<Vec<SessionRecord>, StoreError> {
        match self.chat_workspace_id()? {
            Some(workspace) => self.list_archived_sessions(&workspace),
            None => Ok(Vec::new()),
        }
    }

    /// Returns the hidden chat workspace id without creating the workspace.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the workspace row.
    pub fn chat_workspace_id(&self) -> Result<Option<ProjectId>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT id FROM projects WHERE kind = 'chat'", [], |row| {
                row.get::<_, String>(0)
            })
            .optional()?
            .map(ProjectId::new))
    }
}
