//! Moves a chat session into a project: the session row, its checkpoints, and one system note.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use tether_types::{MessagePart, ProjectId, Role, SessionId};

use crate::session_rows::{insert_message, insert_part};
use crate::{Store, StoreError};

/// The folder that a moved chat's files get inside its project: `from-chat-` and the first eight
/// characters of the session id, in lower case.
#[must_use]
pub fn chat_move_folder_name(session_id: &SessionId) -> String {
    let short = session_id
        .as_str()
        .chars()
        .take(8)
        .collect::<String>()
        .to_lowercase();
    format!("from-chat-{short}")
}

/// Checks that a chat may move into a project. Runs inside the move's transaction.
fn check_chat_move(
    tx: &Transaction<'_>,
    session_id: &SessionId,
    project_id: &ProjectId,
) -> Result<(), StoreError> {
    let (status, archived, source): (String, i64, String) = tx
        .query_row(
            "SELECT status, archived, project_id FROM sessions WHERE id = ?1",
            [session_id.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or(StoreError::MissingSessionRow)?;
    let source_kind: String = tx.query_row(
        "SELECT kind FROM projects WHERE id = ?1",
        [source.as_str()],
        |row| row.get(0),
    )?;
    if source_kind != "chat" {
        return Err(StoreError::SessionNotChat);
    }
    if archived != 0 {
        return Err(StoreError::SessionArchived);
    }
    if status != "idle" {
        return Err(StoreError::SessionBusy);
    }
    let (target_kind, target_archived): (String, Option<i64>) = tx
        .query_row(
            "SELECT kind, archived_at FROM projects WHERE id = ?1",
            [project_id.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(StoreError::MissingProject)?;
    if target_kind != "project" {
        return Err(StoreError::MissingProject);
    }
    if target_archived.is_some() {
        return Err(StoreError::ProjectArchived);
    }
    Ok(())
}

impl Store {
    /// Moves a chat into a project in one transaction. It deletes the chat's checkpoints, appends
    /// one system note that names the folder, and keeps the activity time.
    ///
    /// The session must be a chat, idle, and not archived. The target must be a project that is
    /// not archived to a file. The file copy is the caller's job.
    ///
    /// # Errors
    /// Returns `MissingSessionRow` for an unknown session, `SessionNotChat` for a project session,
    /// `SessionBusy` for a session that is not idle, `SessionArchived` for an archived chat,
    /// `MissingProject` for an unknown target or the chat workspace, `ProjectArchived` for an
    /// archived target, or a database error.
    pub fn move_chat_session_to_project(
        &mut self,
        session_id: &SessionId,
        project_id: &ProjectId,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_chat_move(&tx, session_id, project_id)?;
        tx.execute(
            "UPDATE sessions SET project_id = ?2 WHERE id = ?1",
            params![session_id.as_str(), project_id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM checkpoint_files WHERE checkpoint_id IN (
                 SELECT id FROM checkpoints WHERE session_id = ?1)",
            [session_id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM checkpoints WHERE session_id = ?1",
            [session_id.as_str()],
        )?;
        let note = format!(
            "This chat moved to a project. Your earlier files are now in the folder \"{}\".",
            chat_move_folder_name(session_id)
        );
        let message = insert_message(&tx, session_id, Role::SystemNote, now_ms)?;
        insert_part(&tx, &message, 0, &MessagePart::Text { text: note })?;
        tx.commit()?;
        Ok(())
    }
}
