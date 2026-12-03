//! Per-project Linux network permission.

use tether_types::ProjectId;

use crate::{Store, StoreError};

impl Store {
    /// Reads the project network setting. `None` means the user has not chosen.
    ///
    /// # Errors
    /// Returns an error when the project is missing or the database cannot be read.
    pub fn project_network_state(
        &self,
        project_id: &ProjectId,
    ) -> Result<Option<bool>, StoreError> {
        self.conn
            .query_row(
                "SELECT (SELECT allowed FROM project_network WHERE project_id = p.id) FROM projects p WHERE p.id = ?1",
                [project_id.as_str()],
                |row| row.get::<_, Option<i64>>(0),
            )
            .map(|allowed| allowed.map(|value| value != 0))
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => StoreError::MissingProject,
                error => StoreError::Sqlite(error),
            })
    }

    /// Reads whether a project has network access, treating an unset choice as off.
    ///
    /// # Errors
    /// Returns an error when the project is missing or the database cannot be read.
    pub fn project_network(&self, project_id: &ProjectId) -> Result<bool, StoreError> {
        Ok(self.project_network_state(project_id)?.unwrap_or(false))
    }

    /// Saves the project network setting.
    ///
    /// # Errors
    /// Returns an error when the project is missing or the database cannot be written.
    pub fn set_project_network(
        &self,
        project_id: &ProjectId,
        allowed: bool,
        updated_at: i64,
    ) -> Result<(), StoreError> {
        if self.project_path(project_id)?.is_none() {
            return Err(StoreError::MissingProject);
        }
        let changed = self.conn.execute(
            "INSERT INTO project_network (project_id, allowed, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(project_id) DO UPDATE SET allowed = excluded.allowed, updated_at = excluded.updated_at",
            rusqlite::params![project_id.as_str(), i64::from(allowed), updated_at],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingProject);
        }
        Ok(())
    }
}
