//! Project deletion guards and storage summaries.

use rusqlite::{TransactionBehavior, params};
use tether_types::ProjectId;

use crate::{Store, StoreError};

const RUNNING_QUERY: &str = "SELECT EXISTS(
    SELECT 1 FROM sessions
    WHERE project_id = ?1 AND status IN ('requesting', 'streaming', 'checking_tool', 'running_tool', 'awaiting_approval')
)";

/// Storage totals for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectStorage {
    /// The project id.
    pub project_id: ProjectId,
    /// Number of sessions saved for the project.
    pub session_count: u64,
    /// Total SQL string length of all message part JSON bodies.
    pub history_bytes: u64,
}

impl Store {
    /// Returns whether a project has a session in an active turn or approval.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the session rows.
    pub fn project_has_running_session(&self, id: &ProjectId) -> Result<bool, StoreError> {
        self.conn
            .query_row(RUNNING_QUERY, [id.as_str()], |row| row.get(0))
            .map_err(Into::into)
    }

    /// Deletes a project and all rows that cascade from it after the running check.
    ///
    /// # Errors
    /// Returns ProjectBusy when a session is active, MissingProject when the
    /// project does not exist, or a database error.
    pub fn delete_project_data(&mut self, id: &ProjectId) -> Result<(), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            [id.as_str()],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(StoreError::MissingProject);
        }
        crate::chat_workspace::refuse_chat_workspace(&tx, id)?;
        let busy: bool = tx.query_row(RUNNING_QUERY, [id.as_str()], |row| row.get(0))?;
        if busy {
            return Err(StoreError::ProjectBusy);
        }
        tx.execute("DELETE FROM projects WHERE id = ?1", params![id.as_str()])?;
        tx.commit()?;
        Ok(())
    }

    /// Returns session counts and message history sizes for every project.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the project history or a size
    /// does not fit in the public unsigned counters.
    pub fn project_storage(&self) -> Result<Vec<ProjectStorage>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT p.id, COUNT(DISTINCT s.id), COALESCE(SUM(length(mp.body_json)), 0)
             FROM projects p
             LEFT JOIN sessions s ON s.project_id = p.id AND s.origin = 'user'
             LEFT JOIN messages m ON m.session_id = s.id
             LEFT JOIN message_parts mp ON mp.message_id = m.id
             WHERE p.kind = 'project'
             GROUP BY p.id
             ORDER BY p.id",
        )?;
        let rows = statement.query_map([], |row| {
            let session_count = row.get::<_, i64>(1)?;
            let history_bytes = row.get::<_, i64>(2)?;
            Ok((row.get::<_, String>(0)?, session_count, history_bytes))
        })?;
        rows.map(|row| {
            let (project_id, session_count, history_bytes) = row?;
            Ok(ProjectStorage {
                project_id: ProjectId::new(project_id),
                session_count: u64::try_from(session_count)
                    .map_err(|_| StoreError::SessionCounterOverflow)?,
                history_bytes: u64::try_from(history_bytes)
                    .map_err(|_| StoreError::SessionCounterOverflow)?,
            })
        })
        .collect()
    }
}
