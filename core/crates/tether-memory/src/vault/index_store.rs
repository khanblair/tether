//! The vault index backend contract and its SQLite adapter.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use tether_store::vault_index::{VaultLinkIndexRow, VaultNoteIndexRow};
use tether_store::{Store, StoreError};

use super::{VaultIndex, VaultLink, VaultNote};

/// Stores the derived vault index without owning the source files.
pub trait VaultIndexStore {
    /// Backend error type.
    type Error;

    /// Replaces every cached row for one vault.
    ///
    /// # Errors
    /// Returns the backend error when the rows cannot be stored.
    fn rebuild(
        &mut self,
        vault_id: &str,
        root: &Path,
        index: &VaultIndex,
    ) -> Result<(), Self::Error>;

    /// Updates one note and its outgoing links.
    ///
    /// # Errors
    /// Returns the backend error when the row cannot be stored.
    fn upsert_note(
        &mut self,
        vault_id: &str,
        root: &Path,
        note: &VaultNote,
        links: &[VaultLink],
    ) -> Result<(), Self::Error>;

    /// Removes one note and its outgoing links.
    ///
    /// # Errors
    /// Returns the backend error when the row cannot be removed.
    fn remove_note(&mut self, vault_id: &str, path: &str) -> Result<(), Self::Error>;
}

impl VaultIndexStore for Store {
    type Error = StoreError;

    fn rebuild(
        &mut self,
        vault_id: &str,
        root: &Path,
        index: &VaultIndex,
    ) -> Result<(), Self::Error> {
        let notes = index
            .notes
            .values()
            .map(|note| note_row(root, note))
            .collect::<Vec<_>>();
        let links = index.links.iter().map(link_row).collect::<Vec<_>>();
        self.replace_vault_index(vault_id, &notes, &links)
    }

    fn upsert_note(
        &mut self,
        vault_id: &str,
        root: &Path,
        note: &VaultNote,
        links: &[VaultLink],
    ) -> Result<(), Self::Error> {
        let row = note_row(root, note);
        let links = links.iter().map(link_row).collect::<Vec<_>>();
        self.upsert_vault_note(vault_id, &row, &links)
    }

    fn remove_note(&mut self, vault_id: &str, path: &str) -> Result<(), Self::Error> {
        self.remove_vault_note(vault_id, path)
    }
}

fn note_row(root: &Path, note: &VaultNote) -> VaultNoteIndexRow {
    let metadata = root.join(&note.path).metadata().ok();
    VaultNoteIndexRow {
        path: note.path.clone(),
        title: note.title.clone(),
        frontmatter_json: frontmatter_json(note),
        headings_json: json_array(&note.headings),
        tags: json_array(&note.tags),
        mtime: metadata
            .and_then(|value| value.modified().ok())
            .and_then(epoch_millis)
            .unwrap_or_default(),
        size: i64::try_from(note.source.len()).unwrap_or(i64::MAX),
        content_hash: content_hash(&note.source),
        indexed_at: now_millis(),
    }
}

fn link_row(link: &VaultLink) -> VaultLinkIndexRow {
    VaultLinkIndexRow {
        source_path: link.source_path.clone(),
        target: link.target.clone(),
        kind: link.kind.as_str().to_owned(),
        resolved_path: link.resolved_path.clone(),
        line: i64::from(link.line),
    }
}

fn frontmatter_json(note: &VaultNote) -> String {
    let fields = [
        ("title", note.title.as_str()),
        ("description", note.description.as_str()),
        ("type", note.note_type.as_deref().unwrap_or("")),
        ("created", note.created.as_deref().unwrap_or("")),
        ("updated", note.updated.as_deref().unwrap_or("")),
    ];
    let body = fields
        .iter()
        .map(|(key, value)| format!("\"{key}\":\"{}\"", json_escape(value)))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{body}}}")
}

fn json_array(values: &[String]) -> String {
    let items = values
        .iter()
        .map(|value| format!("\"{}\"", json_escape(value)))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn json_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn content_hash(source: &str) -> String {
    blake3::hash(source.as_bytes()).to_hex().to_string()
}

fn epoch_millis(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
}

fn now_millis() -> i64 {
    epoch_millis(SystemTime::now()).unwrap_or_default()
}
