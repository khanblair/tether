//! Transcript reads and writes: messages, their parts, and turn commits.

use rusqlite::{TransactionBehavior, params};
use tether_types::{Message, MessageId, MessagePart, Role, SessionId};

use super::parse_enum;
use crate::session_rows::{insert_message, insert_part};
use crate::session_title::one_line_title;
use crate::{Store, StoreError};

impl Store {
    /// Loads transcript messages and their parts in sequence order.
    ///
    /// # Errors
    /// Returns an error when a saved row or part is invalid.
    pub fn messages(&self, id: &SessionId) -> Result<Vec<Message>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT id, role, seq, created_at, rewound FROM messages WHERE session_id = ?1 ORDER BY seq",
        )?;
        let rows = statement.query_map([id.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, bool>(4)?,
            ))
        })?;
        let mut messages = Vec::new();
        for row in rows {
            let (message_id, role, seq, created_at_ms, rewound) = row?;
            let message_id = MessageId::new(message_id);
            messages.push(Message {
                id: message_id.clone(),
                session_id: id.clone(),
                role: parse_enum("role", role)?,
                seq: u32::try_from(seq).map_err(|_| StoreError::SessionCounterOverflow)?,
                created_at_ms,
                rewound,
                parts: self.message_parts(&message_id)?,
            });
        }
        Ok(messages)
    }

    fn message_parts(&self, id: &MessageId) -> Result<Vec<MessagePart>, StoreError> {
        let mut statement = self
            .conn
            .prepare("SELECT body_json FROM message_parts WHERE message_id = ?1 ORDER BY seq")?;
        let rows = statement.query_map([id.as_str()], |row| row.get::<_, String>(0))?;
        rows.map(|row| serde_json::from_str(&row?).map_err(StoreError::MessagePartJson))
            .collect()
    }

    /// Saves the user text and enters Requesting in one transaction.
    ///
    /// # Errors
    /// Returns an error when the session is absent or SQLite fails.
    pub fn begin_turn(
        &mut self,
        id: &SessionId,
        text: &str,
        now_ms: i64,
    ) -> Result<MessageId, StoreError> {
        self.begin_turn_with_parts(id, text, &[], now_ms)
    }

    /// Saves the user text and additional structured parts in one transaction.
    ///
    /// # Errors
    /// Returns an error when the session is absent or SQLite fails.
    pub fn begin_turn_with_parts(
        &mut self,
        id: &SessionId,
        text: &str,
        extra_parts: &[MessagePart],
        now_ms: i64,
    ) -> Result<MessageId, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let message_id = insert_message(&tx, id, Role::User, now_ms)?;
        insert_part(
            &tx,
            &message_id,
            0,
            &MessagePart::Text {
                text: text.to_owned(),
            },
        )?;
        for (position, part) in extra_parts.iter().enumerate() {
            let position =
                i64::try_from(position + 1).map_err(|_| StoreError::SessionCounterOverflow)?;
            insert_part(&tx, &message_id, position, part)?;
        }
        let title = one_line_title(text);
        let changed = tx.execute(
            "UPDATE sessions SET title = CASE WHEN title = '' THEN ?2 ELSE title END, status = 'requesting', updated_at = ?3 WHERE id = ?1",
            params![id.as_str(), title, now_ms],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingSessionRow);
        }
        tx.commit()?;
        Ok(message_id)
    }

    /// Starts an assistant message when the first output arrives.
    ///
    /// # Errors
    /// Returns an error when the session is absent or SQLite fails.
    pub fn create_assistant_message(
        &mut self,
        id: &SessionId,
        now_ms: i64,
    ) -> Result<MessageId, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let message_id = insert_message(&tx, id, Role::Assistant, now_ms)?;
        tx.commit()?;
        Ok(message_id)
    }

    /// Appends one complete assistant or tool message and its parts atomically.
    ///
    /// # Errors
    /// Returns an error when SQLite fails, a part cannot be encoded, or the sequence overflows.
    pub fn append_message(
        &mut self,
        session_id: &SessionId,
        role: Role,
        parts: &[MessagePart],
        now_ms: i64,
    ) -> Result<Message, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = insert_message(&tx, session_id, role, now_ms)?;
        let seq: i64 = tx.query_row(
            "SELECT seq FROM messages WHERE id = ?1",
            [id.as_str()],
            |row| row.get(0),
        )?;
        for (position, part) in parts.iter().enumerate() {
            let position =
                i64::try_from(position).map_err(|_| StoreError::SessionCounterOverflow)?;
            insert_part(&tx, &id, position, part)?;
        }
        let seq = u32::try_from(seq).map_err(|_| StoreError::SessionCounterOverflow)?;
        tx.commit()?;
        Ok(Message {
            id,
            session_id: session_id.clone(),
            role,
            seq,
            created_at_ms: now_ms,
            rewound: false,
            parts: parts.to_vec(),
        })
    }

    /// Replaces the in-progress text and thinking parts atomically.
    ///
    /// # Errors
    /// Returns an error when SQLite or JSON encoding fails.
    pub fn save_assistant_parts(
        &mut self,
        id: &MessageId,
        text: &str,
        thinking: &str,
    ) -> Result<(), StoreError> {
        let mut parts = Vec::new();
        if !thinking.is_empty() {
            parts.push(MessagePart::Thinking {
                text: thinking.to_owned(),
            });
        }
        if !text.is_empty() {
            parts.push(MessagePart::Text {
                text: text.to_owned(),
            });
        }
        self.replace_message_parts(id, &parts)
    }

    /// Replaces the parts of one saved message in a transaction.
    ///
    /// # Errors
    /// Returns an error when SQLite or JSON encoding fails.
    pub fn replace_message_parts(
        &mut self,
        id: &MessageId,
        parts: &[MessagePart],
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM message_parts WHERE message_id = ?1",
            [id.as_str()],
        )?;
        for (position, part) in parts.iter().enumerate() {
            let position =
                i64::try_from(position).map_err(|_| StoreError::SessionCounterOverflow)?;
            insert_part(&tx, id, position, part)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Appends structured parts to an existing message.
    ///
    /// # Errors
    /// Returns an error when SQLite or JSON encoding fails.
    pub fn append_message_parts(
        &mut self,
        id: &MessageId,
        parts: &[MessagePart],
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let next: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), -1) + 1 FROM message_parts WHERE message_id = ?1",
            [id.as_str()],
            |row| row.get(0),
        )?;
        for (offset, part) in parts.iter().enumerate() {
            let seq = next
                .checked_add(i64::try_from(offset).map_err(|_| StoreError::SessionCounterOverflow)?)
                .ok_or(StoreError::SessionCounterOverflow)?;
            insert_part(&tx, id, seq, part)?;
        }
        tx.commit()?;
        Ok(())
    }
}
