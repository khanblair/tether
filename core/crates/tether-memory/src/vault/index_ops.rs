//! File operations that keep a derived vault index in sync.

use std::fs;
use std::io;
use std::path::PathBuf;

use super::tools::{VaultStore, checked_target_path};
use super::{VaultError, VaultIndex, VaultIndexStore};

impl VaultStore {
    /// Writes a note and updates its derived SQLite row.
    ///
    /// # Errors
    /// Returns a vault or backend error.
    pub fn write_indexed<S: VaultIndexStore>(
        &self,
        vault_id: &str,
        path: &str,
        source: &str,
        backend: &mut S,
    ) -> Result<(), VaultError>
    where
        S::Error: std::fmt::Display,
    {
        self.write(path, source)?;
        let index = self.index()?;
        let note = index.notes.get(path).ok_or(VaultError::MissingNote)?;
        let links = index
            .links
            .iter()
            .filter(|link| link.source_path == path)
            .cloned()
            .collect::<Vec<_>>();
        backend
            .upsert_note(vault_id, &self.root, note, &links)
            .map_err(|error| VaultError::Index(error.to_string()))
    }

    /// Removes a note and its derived SQLite row.
    ///
    /// # Errors
    /// Returns a vault or backend error.
    pub fn remove_indexed<S: VaultIndexStore>(
        &self,
        vault_id: &str,
        path: &str,
        backend: &mut S,
    ) -> Result<(), VaultError>
    where
        S::Error: std::fmt::Display,
    {
        self.remove(path)?;
        backend
            .remove_note(vault_id, path)
            .map_err(|error| VaultError::Index(error.to_string()))
    }

    /// Rebuilds all derived rows from the current vault files.
    ///
    /// # Errors
    /// Returns a vault or backend error.
    pub fn rebuild_index<S: VaultIndexStore>(
        &self,
        vault_id: &str,
        backend: &mut S,
    ) -> Result<VaultIndex, VaultError>
    where
        S::Error: std::fmt::Display,
    {
        let index = self.index()?;
        backend
            .rebuild(vault_id, &self.root, &index)
            .map_err(|error| VaultError::Index(error.to_string()))?;
        Ok(index)
    }

    /// Deletes a note from the file-backed vault.
    ///
    /// # Errors
    /// Returns an invalid path, a missing note, or a filesystem failure.
    pub fn remove(&self, path: &str) -> Result<(), VaultError> {
        let target = self.target_path(path)?;
        match fs::remove_file(target) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(VaultError::MissingNote),
            Err(error) => Err(error.into()),
        }
    }

    pub(super) fn target_path(&self, path: &str) -> Result<PathBuf, VaultError> {
        checked_target_path(&self.root, path)
    }
}
