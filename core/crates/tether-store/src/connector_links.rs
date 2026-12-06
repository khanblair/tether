//! Linked chats for external connectors.

use rusqlite::params;

use crate::{Store, StoreError};

/// One linked connector chat.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorLink {
    /// Connector identifier.
    pub connector: String,
    /// Connector chat identifier.
    pub chat_id: String,
    /// User-facing chat label.
    pub label: String,
    /// Pairing completion time in milliseconds.
    pub paired_at_ms: i64,
    /// Last observed event time in milliseconds.
    pub last_seen_ms: Option<i64>,
}

impl Store {
    /// Creates or replaces one linked chat.
    ///
    /// # Errors
    /// Returns a database error when the row cannot be written.
    pub fn link_chat(
        &self,
        connector: &str,
        chat_id: &str,
        label: &str,
        paired_at_ms: i64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO connector_links (connector, chat_id, label, paired_at_ms, last_seen_ms)
             VALUES (?1, ?2, ?3, ?4, NULL)
             ON CONFLICT(connector, chat_id) DO UPDATE SET label = excluded.label,
                 paired_at_ms = excluded.paired_at_ms, last_seen_ms = NULL",
            params![connector, chat_id, label, paired_at_ms],
        )?;
        Ok(())
    }

    /// Removes one linked chat.
    ///
    /// # Errors
    /// Returns a database error when the row cannot be removed.
    pub fn unlink_chat(&self, connector: &str, chat_id: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "DELETE FROM connector_links WHERE connector = ?1 AND chat_id = ?2",
            params![connector, chat_id],
        )?;
        Ok(())
    }

    /// Returns whether one chat is linked to a connector.
    ///
    /// # Errors
    /// Returns a database error when the row cannot be read.
    pub fn is_linked(&self, connector: &str, chat_id: &str) -> Result<bool, StoreError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM connector_links WHERE connector = ?1 AND chat_id = ?2)",
            params![connector, chat_id],
            |row| row.get(0),
        )?)
    }

    /// Lists linked chats for one connector.
    ///
    /// # Errors
    /// Returns a database error when the rows cannot be read.
    pub fn list_links(&self, connector: &str) -> Result<Vec<ConnectorLink>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT connector, chat_id, label, paired_at_ms, last_seen_ms
             FROM connector_links WHERE connector = ?1 ORDER BY paired_at_ms, chat_id",
        )?;
        let rows = statement.query_map([connector], |row| {
            Ok(ConnectorLink {
                connector: row.get(0)?,
                chat_id: row.get(1)?,
                label: row.get(2)?,
                paired_at_ms: row.get(3)?,
                last_seen_ms: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Updates the last event time for one linked chat.
    ///
    /// # Errors
    /// Returns a database error when the row cannot be updated.
    pub fn touch_link(
        &self,
        connector: &str,
        chat_id: &str,
        last_seen_ms: i64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE connector_links SET last_seen_ms = ?3
             WHERE connector = ?1 AND chat_id = ?2",
            params![connector, chat_id, last_seen_ms],
        )?;
        Ok(())
    }
}
