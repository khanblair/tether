//! SQLite operations for the rebuildable vault index.

use rusqlite::{Connection, params};

use crate::{Store, StoreError};

/// One note row for the vault cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultNoteIndexRow {
    /// Relative Markdown path.
    pub path: String,
    /// Display title.
    pub title: String,
    /// Frontmatter encoded as JSON.
    pub frontmatter_json: String,
    /// Headings encoded as a JSON array.
    pub headings_json: String,
    /// Tags encoded as a JSON array.
    pub tags: String,
    /// File modification time in milliseconds since the Unix epoch.
    pub mtime: i64,
    /// File size in bytes.
    pub size: i64,
    /// Content hash supplied by the file indexer.
    pub content_hash: String,
    /// Indexing time in milliseconds since the Unix epoch.
    pub indexed_at: i64,
}

/// One link row for the vault cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultLinkIndexRow {
    /// Source note path.
    pub source_path: String,
    /// Target as written in the wikilink.
    pub target: String,
    /// Link kind, either `wikilink` or `embed`.
    pub kind: String,
    /// Resolved note path, or `None` for a missing target.
    pub resolved_path: Option<String>,
    /// One-based source line.
    pub line: i64,
}

impl Store {
    /// Replaces all cached rows for one vault in one transaction.
    ///
    /// # Errors
    /// Returns an error when SQLite rejects a row.
    pub fn replace_vault_index(
        &mut self,
        vault_id: &str,
        notes: &[VaultNoteIndexRow],
        links: &[VaultLinkIndexRow],
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM vault_links WHERE vault_id = ?1", [vault_id])?;
        tx.execute("DELETE FROM vault_notes WHERE vault_id = ?1", [vault_id])?;
        insert_notes(&tx, vault_id, notes)?;
        insert_links(&tx, vault_id, links)?;
        Ok(tx.commit()?)
    }

    /// Inserts or replaces one note and its outgoing links.
    ///
    /// # Errors
    /// Returns an error when SQLite rejects a row.
    pub fn upsert_vault_note(
        &mut self,
        vault_id: &str,
        note: &VaultNoteIndexRow,
        links: &[VaultLinkIndexRow],
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM vault_links WHERE vault_id = ?1 AND source_path = ?2",
            params![vault_id, note.path],
        )?;
        insert_notes(&tx, vault_id, std::slice::from_ref(note))?;
        insert_links(&tx, vault_id, links)?;
        Ok(tx.commit()?)
    }

    /// Removes one note and all links originating in it.
    ///
    /// # Errors
    /// Returns an error when SQLite rejects the delete.
    pub fn remove_vault_note(&mut self, vault_id: &str, path: &str) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM vault_links WHERE vault_id = ?1 AND source_path = ?2",
            params![vault_id, path],
        )?;
        tx.execute(
            "DELETE FROM vault_notes WHERE vault_id = ?1 AND path = ?2",
            params![vault_id, path],
        )?;
        Ok(tx.commit()?)
    }

    /// Reads cached notes for one vault in path order.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the rows.
    pub fn vault_notes(&self, vault_id: &str) -> Result<Vec<VaultNoteIndexRow>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT path, title, frontmatter_json, headings_json, tags, mtime, size,
                    content_hash, indexed_at
             FROM vault_notes WHERE vault_id = ?1 ORDER BY path",
        )?;
        let rows = statement.query_map([vault_id], |row| {
            Ok(VaultNoteIndexRow {
                path: row.get(0)?,
                title: row.get(1)?,
                frontmatter_json: row.get(2)?,
                headings_json: row.get(3)?,
                tags: row.get(4)?,
                mtime: row.get(5)?,
                size: row.get(6)?,
                content_hash: row.get(7)?,
                indexed_at: row.get(8)?,
            })
        })?;
        rows.map(|row| row.map_err(StoreError::from)).collect()
    }

    /// Reads cached links for one vault in source and line order.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the rows.
    pub fn vault_links(&self, vault_id: &str) -> Result<Vec<VaultLinkIndexRow>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT source_path, target, kind, resolved_path, line
             FROM vault_links WHERE vault_id = ?1 ORDER BY source_path, line, id",
        )?;
        let rows = statement.query_map([vault_id], |row| {
            Ok(VaultLinkIndexRow {
                source_path: row.get(0)?,
                target: row.get(1)?,
                kind: row.get(2)?,
                resolved_path: row.get(3)?,
                line: row.get(4)?,
            })
        })?;
        rows.map(|row| row.map_err(StoreError::from)).collect()
    }
}

fn insert_notes(
    conn: &Connection,
    vault_id: &str,
    notes: &[VaultNoteIndexRow],
) -> Result<(), StoreError> {
    for note in notes {
        conn.execute(
            "INSERT INTO vault_notes
             (vault_id, path, title, frontmatter_json, headings_json, tags, mtime, size,
              content_hash, indexed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(vault_id, path) DO UPDATE SET
               title = excluded.title,
               frontmatter_json = excluded.frontmatter_json,
               headings_json = excluded.headings_json,
               tags = excluded.tags,
               mtime = excluded.mtime,
               size = excluded.size,
               content_hash = excluded.content_hash,
               indexed_at = excluded.indexed_at",
            params![
                vault_id,
                note.path,
                note.title,
                note.frontmatter_json,
                note.headings_json,
                note.tags,
                note.mtime,
                note.size,
                note.content_hash,
                note.indexed_at,
            ],
        )?;
    }
    Ok(())
}

fn insert_links(
    conn: &Connection,
    vault_id: &str,
    links: &[VaultLinkIndexRow],
) -> Result<(), StoreError> {
    for link in links {
        conn.execute(
            "INSERT INTO vault_links
             (vault_id, source_path, target, kind, resolved_path, line)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                vault_id,
                link.source_path,
                link.target,
                link.kind,
                link.resolved_path,
                link.line,
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrations::{MIGRATIONS, apply};
    use rusqlite::Connection;

    fn note(path: &str) -> VaultNoteIndexRow {
        VaultNoteIndexRow {
            path: path.into(),
            title: path.into(),
            frontmatter_json: "{}".into(),
            headings_json: "[]".into(),
            tags: "[]".into(),
            mtime: 1,
            size: 2,
            content_hash: "hash".into(),
            indexed_at: 3,
        }
    }

    fn link(source_path: &str, resolved_path: Option<&str>) -> VaultLinkIndexRow {
        VaultLinkIndexRow {
            source_path: source_path.into(),
            target: "Target".into(),
            kind: "wikilink".into(),
            resolved_path: resolved_path.map(str::to_owned),
            line: 1,
        }
    }

    #[test]
    fn migration_creates_vault_tables_on_fresh_database() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(
            store.schema_version().unwrap(),
            crate::migrations::latest(MIGRATIONS)
        );
        for table in ["vault_notes", "vault_links"] {
            let count: i64 = store
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "{table}");
        }
    }

    #[test]
    fn migration_creates_vault_tables_on_an_existing_database() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..19]).unwrap();
        apply(&mut conn, MIGRATIONS).unwrap();
        let store = Store { conn };
        let count: i64 = store
            .conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('vault_notes')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 10);
    }

    #[test]
    fn replace_and_incremental_operations_keep_unresolved_links() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .replace_vault_index("p", &[note("Source.md")], &[link("Source.md", None)])
            .unwrap();
        let unresolved: Option<String> = store
            .conn
            .query_row(
                "SELECT resolved_path FROM vault_links WHERE vault_id = 'p'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(unresolved, None);
        store
            .upsert_vault_note("p", &note("Target.md"), &[])
            .unwrap();
        store.remove_vault_note("p", "Source.md").unwrap();
        let count: i64 = store
            .conn
            .query_row(
                "SELECT COUNT(*) FROM vault_notes WHERE vault_id = 'p'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
