//! Shared MCP secret reference and cleanup helpers.

use std::collections::HashSet;
use tether_mcp::Secret;
use tether_secrets::{SecretRef, SecretStore};
use tether_store::{
    McpServerEnvRecord, McpServerHeaderRecord, McpServerUpdate, McpServerUrlSecretRecord,
};

use crate::mcp_types::McpRuntimeError;

/// Builds one secret reference for a server update.
pub(crate) fn secret_reference(
    server_id: &str,
    kind: char,
    generation: i64,
    index: usize,
) -> String {
    format!(
        "mcp-{}-{kind}-{generation:x}-{index}",
        server_id.to_ascii_lowercase()
    )
}

pub(crate) fn delete_references(store: &SecretStore, references: &[String]) {
    for reference in references {
        if let Ok(reference) = SecretRef::new(reference) {
            drop(store.delete(&reference));
        }
    }
}

pub(crate) fn delete_reference(
    store: &SecretStore,
    reference: &str,
) -> Result<(), McpRuntimeError> {
    let reference = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
    store
        .delete(&reference)
        .map_err(|_| McpRuntimeError::Unavailable)
}

pub(crate) fn new_references(
    old_headers: &[McpServerHeaderRecord],
    old_env: &[McpServerEnvRecord],
    old_url: &[McpServerUrlSecretRecord],
    groups: &[&[(String, String)]],
) -> Vec<String> {
    let old = old_headers
        .iter()
        .map(|row| row.secret_ref.as_str())
        .chain(old_env.iter().map(|row| row.secret_ref.as_str()))
        .chain(old_url.iter().map(|row| row.secret_ref.as_str()))
        .collect::<HashSet<_>>();
    groups
        .iter()
        .flat_map(|group| group.iter())
        .filter(|(_, reference)| !old.contains(reference.as_str()))
        .map(|(_, reference)| reference.clone())
        .collect()
}

#[expect(
    clippy::excessive_nesting,
    reason = "The three validated secret groups are written in order."
)]
pub(crate) fn put_values(
    store: &SecretStore,
    references: &[String],
    groups: &[SecretGroup<'_>],
) -> Result<(), McpRuntimeError> {
    for (rows, values) in groups {
        for ((_, reference), (_, value)) in rows.iter().zip(*values) {
            if !references
                .iter()
                .any(|new_reference| new_reference == reference)
            {
                continue;
            }
            let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
            store
                .put(&secret_ref, &Secret::from_text(value))
                .map_err(|_| McpRuntimeError::Unavailable)?;
        }
    }
    Ok(())
}

type SecretGroup<'a> = (&'a [(String, String)], &'a [(String, String)]);

pub(crate) fn delete_old_references(
    vault: &crate::SecretVault,
    old_headers: &[McpServerHeaderRecord],
    old_env: &[McpServerEnvRecord],
    old_url: &[McpServerUrlSecretRecord],
    replacement: &McpServerUpdate,
) {
    let used = replacement
        .headers
        .iter()
        .chain(&replacement.env)
        .chain(&replacement.url_secrets)
        .map(|(_, reference)| reference.as_str())
        .collect::<HashSet<_>>();
    let old = old_headers
        .iter()
        .map(|row| row.secret_ref.as_str())
        .chain(old_env.iter().map(|row| row.secret_ref.as_str()))
        .chain(old_url.iter().map(|row| row.secret_ref.as_str()))
        .filter(|reference| !used.contains(reference));
    delete_references(&vault.store, &old.map(str::to_owned).collect::<Vec<_>>());
}

/// Header names are case-insensitive on the wire, so a kept header matches ignoring case.
pub(crate) fn same_slot_name(kind: char, saved: &str, wanted: &str) -> bool {
    if kind == 'h' {
        saved.eq_ignore_ascii_case(wanted)
    } else {
        saved == wanted
    }
}

pub(crate) fn read_secret(
    vault: &crate::SecretVault,
    reference: &str,
) -> Result<String, McpRuntimeError> {
    let reference = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
    let secret = vault
        .store
        .get(&reference)
        .map_err(|_| McpRuntimeError::Unavailable)?
        .ok_or(McpRuntimeError::SecretMissing)?;
    secret
        .expose_text()
        .map(str::to_owned)
        .map_err(|_| McpRuntimeError::Unavailable)
}

pub(crate) fn parse_args(value: Option<&str>) -> Vec<String> {
    value
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default()
}
