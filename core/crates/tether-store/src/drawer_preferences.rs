//! Saved visibility of optional drawer destinations.

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::{Store, StoreError};

const KEY: &str = "drawer_visibility";

/// The optional destinations and session list. Home, New session, and Settings are always shown.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each persisted drawer switch is independently optional"
)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawerVisibility {
    /// Project library.
    pub projects: bool,
    /// Sessions waiting for the user.
    pub attention: bool,
    /// Usage and cost.
    pub cost: bool,
    /// Run history.
    pub runs: bool,
    /// Local artifact library.
    pub artifacts: bool,
    /// Scheduled tasks.
    pub schedules: bool,
    /// Skill settings shortcut.
    pub skills: bool,
    /// Recent session list and search.
    pub sessions: bool,
}

impl DrawerVisibility {
    /// The default drawer shows all optional content.
    #[must_use]
    pub const fn all() -> Self {
        Self {
            projects: true,
            attention: true,
            cost: true,
            runs: true,
            artifacts: true,
            schedules: true,
            skills: true,
            sessions: true,
        }
    }
}

impl Default for DrawerVisibility {
    fn default() -> Self {
        Self::all()
    }
}

impl Store {
    /// Reads saved visibility, or the complete default drawer on first use.
    ///
    /// # Errors
    /// Returns an error when storage fails or the saved setting is malformed.
    pub fn drawer_visibility(&self) -> Result<DrawerVisibility, StoreError> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                [KEY],
                |row| row.get(0),
            )
            .optional()?;
        json.map_or_else(
            || Ok(DrawerVisibility::all()),
            |value| serde_json::from_str(&value).map_err(|_| StoreError::InvalidSetting),
        )
    }

    /// Saves the optional drawer destinations together.
    ///
    /// # Errors
    /// Returns an error when the database cannot write the setting.
    pub fn set_drawer_visibility(
        &mut self,
        visibility: DrawerVisibility,
    ) -> Result<(), StoreError> {
        let json = serde_json::to_string(&visibility).map_err(|_| StoreError::InvalidSetting)?;
        self.conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (KEY, json),
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_visibility_defaults_and_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tether.db");
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.drawer_visibility().unwrap(), DrawerVisibility::all());
        let saved = DrawerVisibility {
            artifacts: false,
            sessions: false,
            ..DrawerVisibility::all()
        };
        store.set_drawer_visibility(saved).unwrap();
        drop(store);
        assert_eq!(
            Store::open(&path).unwrap().drawer_visibility().unwrap(),
            saved
        );
    }

    #[test]
    fn newer_fields_keep_their_defaults_when_reading_an_older_setting() {
        let store = Store::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)",
                (KEY, r#"{"projects":false}"#),
            )
            .unwrap();
        let saved = store.drawer_visibility().unwrap();
        assert!(!saved.projects);
        assert!(saved.artifacts);
        assert!(saved.sessions);
    }
}
