//! Queries and updates for unused empty sessions.

use rusqlite::params;
use tether_types::{ModelRef, PermissionMode, ProjectId, SessionId};

use crate::{SessionRecord, Store, StoreError};

impl Store {
    /// Finds the newest reusable empty session in one project.
    ///
    /// Archived, pinned, messaged, and skipped sessions are excluded.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the session ids.
    pub fn find_empty_session(
        &self,
        project_id: &ProjectId,
        skip: &[SessionId],
    ) -> Result<Option<SessionId>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT s.id FROM sessions s
             WHERE s.project_id = ?1 AND s.archived = 0 AND s.origin = 'user' AND s.pinned = 0
               AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.session_id = s.id)
             ORDER BY s.updated_at DESC, s.id DESC",
        )?;
        let ids = statement.query_map([project_id.as_str()], |row| row.get::<_, String>(0))?;
        let ids = ids.collect::<Result<Vec<_>, _>>()?;
        Ok(ids
            .into_iter()
            .map(SessionId::new)
            .find(|id| !skip.iter().any(|skipped| skipped == id)))
    }

    /// Updates an empty session with the settings for reuse.
    ///
    /// The update is guarded by the absence of messages, so a session that receives a message
    /// before this call completes is left unchanged.
    ///
    /// # Errors
    /// Returns `BypassNeedsConfirmation` for Bypass or an error when SQLite cannot update the
    /// session.
    pub fn reuse_empty_session(
        &mut self,
        id: &SessionId,
        model: &ModelRef,
        mode: PermissionMode,
        now_ms: i64,
    ) -> Result<Option<SessionRecord>, StoreError> {
        if mode == PermissionMode::Bypass {
            return Err(StoreError::BypassNeedsConfirmation);
        }
        let changed = self.conn.execute(
            "UPDATE sessions SET provider = ?2, model_id = ?3, mode = ?4, status = 'idle',
             reasoning_effort = NULL, web_search = 1, updated_at = ?5
             WHERE id = ?1 AND NOT EXISTS (
                 SELECT 1 FROM messages WHERE session_id = ?1
             )",
            params![
                id.as_str(),
                model.provider.as_str(),
                model.model_id,
                mode.as_str(),
                now_ms
            ],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        self.load_session(id)
    }

    /// Lists old empty sessions, oldest first.
    ///
    /// Pinned sessions are excluded and archived sessions are included.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the session ids.
    pub fn empty_session_ids(&self, before_ms: i64) -> Result<Vec<SessionId>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT s.id FROM sessions s
             WHERE s.updated_at < ?1 AND s.pinned = 0
               AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.session_id = s.id)
             ORDER BY s.updated_at ASC, s.id ASC",
        )?;
        let ids = statement.query_map([before_ms], |row| row.get::<_, String>(0))?;
        ids.map(|id| Ok(SessionId::new(id?))).collect()
    }
}
