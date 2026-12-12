//! Persistence for the session's saved Bypass reminder.

use rusqlite::{OptionalExtension, params};
use tether_types::SessionId;

use crate::{Store, StoreError};

impl Store {
    /// Saves whether a session was in Bypass without changing its activity time.
    ///
    /// # Errors
    /// Returns `MissingSessionRow` for an unknown id, or a database error.
    pub fn set_session_bypass(&self, id: &SessionId, enabled: bool) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET bypass = ?2 WHERE id = ?1",
            params![id.as_str(), i64::from(enabled)],
        )?;
        (changed == 1)
            .then_some(())
            .ok_or(StoreError::MissingSessionRow)
    }

    /// Reads whether a session was in Bypass when it was last used.
    ///
    /// # Errors
    /// Returns `MissingSessionRow` for an unknown id, or a database error.
    pub fn session_bypass(&self, id: &SessionId) -> Result<bool, StoreError> {
        self.conn
            .query_row(
                "SELECT bypass FROM sessions WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::MissingSessionRow)
    }
}
