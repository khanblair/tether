//! Session and transcript writes. A turn's text is committed before its event is emitted.

use rusqlite::{OptionalExtension, params};
use std::str::FromStr;
use tether_types::{
    ModelRef, PermissionMode, ProjectId, Provider, ReasoningEffort, SessionId, SessionStatus,
    UsageSnapshot,
};
use ulid::Ulid;

pub(crate) use crate::session_rows::parse_enum;
use crate::{Store, StoreError};

mod transcript;

/// Identifies whether a session was created by a person or a scheduled run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOrigin {
    /// A session created by a person.
    User,
    /// A session created for a scheduled run.
    Schedule,
}

impl SessionOrigin {
    /// Every origin, in the order of the schema's CHECK list.
    pub const ALL: [Self; 2] = [Self::User, Self::Schedule];

    /// Returns the text stored in `sessions.origin`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Schedule => "schedule",
        }
    }

    /// Parses the text stored in `sessions.origin`, or returns `None` for unknown text.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|origin| origin.as_str() == value)
    }
}

impl FromStr for SessionOrigin {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value).ok_or(())
    }
}

/// The saved settings and current status of one session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// Session id.
    pub id: SessionId,
    /// Project id.
    pub project_id: ProjectId,
    /// Whether the session was created by a person or a scheduled run.
    pub origin: SessionOrigin,
    /// Display title, taken from the first user message until renamed.
    pub title: String,
    /// Provider for this session.
    pub provider: Provider,
    /// Provider model id.
    pub model_id: String,
    /// Permission mode.
    pub mode: PermissionMode,
    /// Last saved state.
    pub status: SessionStatus,
    /// Creation time in Unix milliseconds.
    pub created_at: i64,
    /// Time of the last change to the session, in Unix milliseconds.
    pub updated_at: i64,
    /// Saved reasoning effort. `None` means the model default.
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Whether provider-native web search is enabled for this session.
    pub web_search: bool,
    /// Whether the session is pinned.
    pub pinned: bool,
}

impl Store {
    /// Returns the saved project directory name.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the project.
    pub fn project_path(&self, id: &ProjectId) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT path FROM projects WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    /// Creates an empty session in an existing project.
    ///
    /// # Errors
    /// Returns an error when the project is absent or SQLite fails.
    pub fn create_session(
        &mut self,
        project_id: &ProjectId,
        model: &ModelRef,
        mode: PermissionMode,
        now_ms: i64,
    ) -> Result<SessionRecord, StoreError> {
        if mode == PermissionMode::Bypass {
            return Err(StoreError::BypassNeedsConfirmation);
        }
        self.create_session_with_origin(project_id, model, mode, now_ms, SessionOrigin::User)
    }

    /// Creates an empty session with an explicit origin in an existing project.
    ///
    /// # Errors
    /// Returns an error when Bypass was not confirmed, the project is absent, or SQLite fails.
    #[expect(
        clippy::too_many_arguments,
        reason = "The origin-aware method keeps the existing session creation arguments and adds origin."
    )]
    pub fn create_session_with_origin(
        &mut self,
        project_id: &ProjectId,
        model: &ModelRef,
        mode: PermissionMode,
        now_ms: i64,
        origin: SessionOrigin,
    ) -> Result<SessionRecord, StoreError> {
        if mode == PermissionMode::Bypass {
            return Err(StoreError::BypassNeedsConfirmation);
        }
        let id = SessionId::new(Ulid::generate().to_string());
        self.conn.execute(
            "INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at, origin) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'idle', ?6, ?6, ?7)",
            params![id.as_str(), project_id.as_str(), model.provider.as_str(), model.model_id, mode.as_str(), now_ms, origin.as_str()],
        )?;
        Ok(SessionRecord {
            id,
            project_id: project_id.clone(),
            origin,
            title: String::new(),
            provider: model.provider,
            model_id: model.model_id.clone(),
            mode,
            status: SessionStatus::Idle,
            created_at: now_ms,
            updated_at: now_ms,
            reasoning_effort: None,
            web_search: true,
            pinned: false,
        })
    }

    /// Marks existing sessions as created by scheduled runs. Unknown ids are ignored.
    ///
    /// # Errors
    /// Returns an error when SQLite fails.
    pub fn mark_sessions_scheduled(&self, session_ids: &[SessionId]) -> Result<(), StoreError> {
        let mut statement = self
            .conn
            .prepare("UPDATE sessions SET origin = ?2 WHERE id = ?1 AND origin <> ?2")?;
        for id in session_ids {
            statement.execute(params![id.as_str(), SessionOrigin::Schedule.as_str()])?;
        }
        Ok(())
    }

    /// Saves a session state.
    ///
    /// # Errors
    /// Returns an error when the session is absent or SQLite fails.
    pub fn set_session_status(
        &self,
        id: &SessionId,
        status: SessionStatus,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET status = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.as_str(), status.as_str(), now_ms],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingSessionRow);
        }
        Ok(())
    }

    /// Adds final token usage to the session total.
    ///
    /// # Errors
    /// Returns an error when a count overflows or SQLite fails.
    pub fn add_session_usage(
        &self,
        id: &SessionId,
        usage: UsageSnapshot,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        let input =
            i64::try_from(usage.tokens_in).map_err(|_| StoreError::SessionCounterOverflow)?;
        let output =
            i64::try_from(usage.tokens_out).map_err(|_| StoreError::SessionCounterOverflow)?;
        let cost =
            i64::try_from(usage.cost_micros).map_err(|_| StoreError::SessionCounterOverflow)?;
        let changed = self.conn.execute(
            "UPDATE sessions SET tokens_in = tokens_in + ?2, tokens_out = tokens_out + ?3, \
             cost_micros = cost_micros + ?4, updated_at = ?5 WHERE id = ?1",
            params![id.as_str(), input, output, cost, now_ms],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingSessionRow);
        }
        Ok(())
    }

    /// Reads accumulated usage for one session.
    ///
    /// # Errors
    /// Returns an error when the session is absent or a count is out of range.
    pub fn session_usage(&self, id: &SessionId) -> Result<UsageSnapshot, StoreError> {
        let row: Option<(i64, i64, i64)> = self
            .conn
            .query_row(
                "SELECT tokens_in, tokens_out, cost_micros FROM sessions WHERE id = ?1",
                [id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let (input, output, cost) = row.ok_or(StoreError::MissingSessionRow)?;
        Ok(UsageSnapshot {
            tokens_in: u64::try_from(input).map_err(|_| StoreError::SessionCounterOverflow)?,
            tokens_out: u64::try_from(output).map_err(|_| StoreError::SessionCounterOverflow)?,
            cost_micros: u64::try_from(cost).map_err(|_| StoreError::SessionCounterOverflow)?,
        })
    }

    /// Returns whether every recorded response for a session had a known price.
    ///
    /// # Errors
    /// Returns an error when the session is absent or SQLite fails.
    pub fn session_price_known(&self, id: &SessionId) -> Result<bool, StoreError> {
        self.conn
            .query_row(
                "SELECT price_known FROM sessions WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::MissingSessionRow)
    }

    /// Marks turns left active by process death as interrupted.
    ///
    /// # Errors
    /// Returns an error when SQLite fails.
    pub fn recover_active_sessions(&self) -> Result<usize, StoreError> {
        Ok(self.conn.execute(
            "UPDATE sessions SET status = 'interrupted' WHERE status NOT IN ('idle', 'interrupted', 'failed')",
            [],
        )?)
    }
}
