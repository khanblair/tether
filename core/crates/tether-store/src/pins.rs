//! Pin state for sessions and projects.

use rusqlite::params;
use tether_types::{ProjectId, SessionId};

use crate::{Store, StoreError};

impl Store {
    /// Sets a session's pin without changing its activity time or status.
    ///
    /// # Errors
    /// Returns `MissingSessionRow` for an unknown id, or a database error.
    pub fn set_session_pinned(&self, id: &SessionId, pinned: bool) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET pinned = ?2 WHERE id = ?1",
            params![id.as_str(), i64::from(pinned)],
        )?;
        (changed == 1)
            .then_some(())
            .ok_or(StoreError::MissingSessionRow)
    }

    /// Sets a project's pin without changing its activity time.
    ///
    /// # Errors
    /// Returns `MissingProject` for an unknown id, or a database error.
    pub fn set_project_pinned(&self, id: &ProjectId, pinned: bool) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE projects SET pinned = ?2 WHERE id = ?1",
            params![id.as_str(), i64::from(pinned)],
        )?;
        (changed == 1)
            .then_some(())
            .ok_or(StoreError::MissingProject)
    }
}
