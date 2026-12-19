//! MCP server edits and URL secret references.

use rusqlite::params;

use crate::{Store, StoreError};

/// The fields and secret references replaced by one MCP server update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerUpdate {
    /// New server name.
    pub name: String,
    /// New URL template.
    pub url: String,
    /// New stdio command, when present.
    pub command: Option<String>,
    /// New JSON encoded stdio arguments, when present.
    pub args_json: Option<String>,
    /// Header secret references.
    pub headers: Vec<(String, String)>,
    /// Environment secret references.
    pub env: Vec<(String, String)>,
    /// URL secret references.
    pub url_secrets: Vec<(String, String)>,
}

/// A saved URL placeholder and its secret-store reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerUrlSecretRecord {
    /// Owning server id.
    pub server_id: String,
    /// Placeholder name.
    pub name: String,
    /// Reference into the secret store.
    pub secret_ref: String,
}

impl Store {
    /// Updates server fields without changing its id, enabled state, or creation time.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot update the row.
    pub fn update_mcp_server(&self, id: &str, update: &McpServerUpdate) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE mcp_servers SET name = ?2, url = ?3, command = ?4, args_json = ?5 WHERE id = ?1",
            params![id, update.name, update.url, update.command, update.args_json],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingMcpServer);
        }
        Ok(())
    }

    /// Lists URL placeholder references for one server.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot read the rows.
    pub fn mcp_server_url_secrets(
        &self,
        server_id: &str,
    ) -> Result<Vec<McpServerUrlSecretRecord>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT server_id, name, secret_ref FROM mcp_server_url_secrets
             WHERE server_id = ?1 ORDER BY name",
        )?;
        Ok(statement
            .query_map([server_id], |row| {
                Ok(McpServerUrlSecretRecord {
                    server_id: row.get(0)?,
                    name: row.get(1)?,
                    secret_ref: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?)
    }

    /// Replaces URL placeholder references for one server.
    ///
    /// # Errors
    /// Returns an error when SQLite cannot update the rows.
    pub fn replace_mcp_server_url_secrets(
        &mut self,
        server_id: &str,
        secrets: &[(String, String)],
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        replace_url_secrets(&tx, server_id, secrets)?;
        Ok(tx.commit()?)
    }

    /// Replaces server fields and all secret reference groups in one transaction.
    ///
    /// # Errors
    /// Returns an error when SQLite rejects any part of the transaction.
    pub fn replace_mcp_server_config(
        &mut self,
        id: &str,
        update: &McpServerUpdate,
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE mcp_servers SET name = ?2, url = ?3, command = ?4, args_json = ?5 WHERE id = ?1",
            params![id, update.name, update.url, update.command, update.args_json],
        )?;
        if changed == 0 {
            return Err(StoreError::MissingMcpServer);
        }
        replace_headers(&tx, id, &update.headers)?;
        replace_env(&tx, id, &update.env)?;
        replace_url_secrets(&tx, id, &update.url_secrets)?;
        Ok(tx.commit()?)
    }
}

fn replace_headers(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    rows: &[(String, String)],
) -> Result<(), StoreError> {
    tx.execute("DELETE FROM mcp_server_headers WHERE server_id = ?1", [id])?;
    for (name, reference) in rows {
        tx.execute(
            "INSERT INTO mcp_server_headers (server_id, header_name, secret_ref) VALUES (?1, ?2, ?3)",
            params![id, name, reference],
        )?;
    }
    Ok(())
}

fn replace_env(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    rows: &[(String, String)],
) -> Result<(), StoreError> {
    tx.execute("DELETE FROM mcp_server_env WHERE server_id = ?1", [id])?;
    for (name, reference) in rows {
        tx.execute(
            "INSERT INTO mcp_server_env (server_id, env_name, secret_ref) VALUES (?1, ?2, ?3)",
            params![id, name, reference],
        )?;
    }
    Ok(())
}

fn replace_url_secrets(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    rows: &[(String, String)],
) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM mcp_server_url_secrets WHERE server_id = ?1",
        [id],
    )?;
    for (name, reference) in rows {
        tx.execute(
            "INSERT INTO mcp_server_url_secrets (server_id, name, secret_ref) VALUES (?1, ?2, ?3)",
            params![id, name, reference],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_replaces_fields_and_url_secrets() {
        let mut store = Store::open_in_memory().unwrap();
        let server = store
            .create_mcp_server("docs", "https://old.test", true, 1)
            .unwrap();
        store
            .replace_mcp_server_config(
                &server.id,
                &McpServerUpdate {
                    name: "new-name".into(),
                    url: "https://new.test/${TOKEN}".into(),
                    command: None,
                    args_json: None,
                    headers: vec![("Authorization".into(), "h-ref".into())],
                    env: Vec::new(),
                    url_secrets: vec![("TOKEN".into(), "u-ref".into())],
                },
            )
            .unwrap();
        assert_eq!(
            store.load_mcp_server(&server.id).unwrap().unwrap().name,
            "new-name"
        );
        assert_eq!(
            store.mcp_server_url_secrets(&server.id).unwrap()[0].name,
            "TOKEN"
        );
    }

    #[test]
    fn url_secret_rows_cascade_on_delete() {
        let mut store = Store::open_in_memory().unwrap();
        let server = store
            .create_mcp_server("docs", "https://old.test", true, 1)
            .unwrap();
        store
            .replace_mcp_server_url_secrets(&server.id, &[("TOKEN".into(), "ref".into())])
            .unwrap();
        store.delete_mcp_server(&server.id).unwrap();
        assert_eq!(store.mcp_server_url_secrets(&server.id).unwrap().len(), 0);
    }
}
