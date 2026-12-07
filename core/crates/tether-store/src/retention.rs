//! Retention settings and database-side retention operations.

use rusqlite::{OptionalExtension, params};

use tether_types::SessionId;

use crate::{Store, StoreError};

const CHECKPOINT_KEY: &str = "checkpoint_retention_days";
const HISTORY_KEY: &str = "history_retention_days";
const CHECKPOINT_DAYS: &[u32] = &[0, 7, 14, 30, 90];
const HISTORY_DAYS: &[u32] = &[0, 90, 180, 365];
const RUNNING_STATUSES: &str =
    "'requesting', 'streaming', 'checking_tool', 'running_tool', 'awaiting_approval'";

impl Store {
    /// Returns the checkpoint retention setting, defaulting to 30 days.
    ///
    /// Zero means keep checkpoint data forever.
    ///
    /// # Errors
    /// Returns InvalidSetting for a malformed or unsupported saved value.
    pub fn checkpoint_retention_days(&self) -> Result<u32, StoreError> {
        self.read_days(CHECKPOINT_KEY, 30, CHECKPOINT_DAYS)
    }

    /// Saves the checkpoint retention setting.
    ///
    /// # Errors
    /// Returns InvalidSetting when days is not one of 0, 7, 14, 30, or 90.
    pub fn set_checkpoint_retention_days(&mut self, days: u32) -> Result<(), StoreError> {
        self.write_days(CHECKPOINT_KEY, days, CHECKPOINT_DAYS)
    }

    /// Returns the history retention setting, defaulting to forever.
    ///
    /// Zero means keep conversation history forever.
    ///
    /// # Errors
    /// Returns InvalidSetting for a malformed or unsupported saved value.
    pub fn history_retention_days(&self) -> Result<u32, StoreError> {
        self.read_days(HISTORY_KEY, 0, HISTORY_DAYS)
    }

    /// Saves the history retention setting.
    ///
    /// # Errors
    /// Returns InvalidSetting when days is not one of 0, 90, 180, or 365.
    pub fn set_history_retention_days(&mut self, days: u32) -> Result<(), StoreError> {
        self.write_days(HISTORY_KEY, days, HISTORY_DAYS)
    }

    /// Marks old checkpoint blobs as pruned while keeping their rows and hashes.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot update checkpoint files.
    pub fn prune_checkpoint_files_older_than(&mut self, cutoff_ms: i64) -> Result<u64, StoreError> {
        let changed = self.conn.execute(
            "UPDATE checkpoint_files SET pruned = 1
             WHERE pruned = 0 AND blob_hash IS NOT NULL
               AND checkpoint_id IN (
                   SELECT id FROM checkpoints WHERE created_at < ?1
               )",
            [cutoff_ms],
        )?;
        u64::try_from(changed).map_err(|_| StoreError::SessionCounterOverflow)
    }

    /// Removes references to old offloaded tool results while keeping their previews.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot update message parts.
    pub fn prune_tool_result_refs_older_than(&mut self, cutoff_ms: i64) -> Result<u64, StoreError> {
        let changed = self.conn.execute(
            "UPDATE message_parts SET body_json = json_set(body_json, '$.result_ref', NULL)
             WHERE kind = 'tool_result'
               AND json_extract(body_json, '$.result_ref') IS NOT NULL
               AND message_id IN (SELECT id FROM messages WHERE created_at < ?1)",
            [cutoff_ms],
        )?;
        u64::try_from(changed).map_err(|_| StoreError::SessionCounterOverflow)
    }

    /// Deletes old sessions except those in an active turn or approval.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot delete sessions.
    pub fn delete_sessions_older_than(&mut self, cutoff_ms: i64) -> Result<u64, StoreError> {
        let sql = format!(
            "DELETE FROM sessions WHERE updated_at < ?1 AND status NOT IN ({RUNNING_STATUSES})"
        );
        let changed = self.conn.execute(&sql, [cutoff_ms])?;
        u64::try_from(changed).map_err(|_| StoreError::SessionCounterOverflow)
    }

    /// Lists the chat sessions that `delete_sessions_older_than` deletes at the same cutoff.
    /// Call it before the delete, so the caller can remove their chat folders.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the session rows.
    pub fn chat_session_ids_older_than(
        &self,
        cutoff_ms: i64,
    ) -> Result<Vec<SessionId>, StoreError> {
        let sql = format!(
            "SELECT s.id FROM sessions s
             JOIN projects p ON p.id = s.project_id
             WHERE p.kind = 'chat' AND s.updated_at < ?1 AND s.status NOT IN ({RUNNING_STATUSES})"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let ids = statement.query_map([cutoff_ms], |row| row.get::<_, String>(0))?;
        ids.map(|id| Ok(SessionId::new(id?))).collect()
    }

    fn read_days(&self, key: &str, default: u32, allowed: &[u32]) -> Result<u32, StoreError> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?;
        let Some(value) = value else {
            return Ok(default);
        };
        let days = value
            .parse::<u32>()
            .map_err(|_| StoreError::InvalidSetting)?;
        allowed
            .contains(&days)
            .then_some(days)
            .ok_or(StoreError::InvalidSetting)
    }

    fn write_days(&mut self, key: &str, days: u32, allowed: &[u32]) -> Result<(), StoreError> {
        if !allowed.contains(&days) {
            return Err(StoreError::InvalidSetting);
        }
        self.conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, days.to_string()],
        )?;
        Ok(())
    }
}
