//! MCP settings updates.

use std::path::Path;
use std::sync::Arc;

use tether_engine::McpManager;
use tether_mcp::{CredentialStore, origin_for_url};
use tether_store::{
    McpServerEnvRecord, McpServerHeaderRecord, McpServerRecord, McpServerUpdate,
    McpServerUrlSecretRecord, Store,
};

use super::McpRuntime;
use super::ops::{
    validate_args, validate_command, validate_env, validate_headers, validate_name, validate_url,
    validate_url_secrets,
};
use crate::SecretVault;
use crate::mcp::secrets::{
    delete_old_references, new_references, parse_args, put_values, read_secret, same_slot_name,
};
use crate::mcp::{
    definition_from_store, delete_references, map_store_error, now_ms, secret_reference,
};
use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpUrlSecretInput};

/// One saved secret slot update. `None` keeps the saved value.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpSecretUpdate {
    /// Slot name.
    pub name: String,
    /// New value, or `None` to keep the saved value.
    pub value: Option<String>,
}

impl std::fmt::Debug for McpSecretUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpSecretUpdate")
            .field("name", &self.name)
            .field("value", &"<secret>")
            .finish()
    }
}

/// An update to one saved MCP server.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerUpdateInput {
    /// Server id.
    pub id: String,
    /// New server name.
    pub name: String,
    /// New HTTP URL template.
    pub url: Option<String>,
    /// New stdio command.
    pub command: Option<String>,
    /// New stdio arguments.
    pub args: Option<Vec<String>>,
    /// Replacement header group.
    pub headers: Option<Vec<McpSecretUpdate>>,
    /// Replacement environment group.
    pub env: Option<Vec<McpSecretUpdate>>,
    /// Replacement URL secret group.
    pub url_secrets: Option<Vec<McpSecretUpdate>>,
}

impl std::fmt::Debug for McpServerUpdateInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpServerUpdateInput")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("command", &self.command)
            .field("args", &self.args)
            .field("headers", &self.headers.as_ref().map(Vec::len))
            .field("env", &self.env.as_ref().map(Vec::len))
            .field("url_secrets", &self.url_secrets.as_ref().map(Vec::len))
            .finish()
    }
}

struct ResolvedSecrets {
    rows: Vec<(String, String)>,
    values: Vec<(String, String)>,
}

#[uniffi::export]
impl McpRuntime {
    /// Updates one saved MCP server and its secret slots.
    ///
    /// # Errors
    /// Returns a validation, storage, or manager error.
    pub fn update_mcp_server(&self, update: McpServerUpdateInput) -> Result<(), McpRuntimeError> {
        self.runtime.block_on(update_mcp_server_async(
            &self.database_path,
            &self.vault,
            &self.manager,
            update,
        ))
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "The update keeps validation, secret writes, transaction, and manager refresh ordered."
)]
pub(crate) async fn update_mcp_server_async(
    database_path: &str,
    vault: &Arc<SecretVault>,
    manager: &Arc<McpManager>,
    update: McpServerUpdateInput,
) -> Result<(), McpRuntimeError> {
    let _update_lock = super::update_lock::lock(Path::new(database_path), &update.id).await;
    let mut store =
        Store::open(Path::new(database_path)).map_err(|_| McpRuntimeError::Unavailable)?;
    let current = store
        .load_mcp_server(&update.id)
        .map_err(map_store_error)?
        .ok_or(McpRuntimeError::NotFound)?;
    validate_name(&update.name)?;
    name_is_available(&store, &update.name, &update.id)?;
    let (url, command, args_json) = server_fields(&current, &update)?;
    let origin_changed =
        current.transport == "http" && origin_for_url(&current.url) != origin_for_url(&url);
    let old_headers = store
        .mcp_server_headers(&update.id)
        .map_err(map_store_error)?;
    let old_env = store.mcp_server_env(&update.id).map_err(map_store_error)?;
    let old_url_secrets = store
        .mcp_server_url_secrets(&update.id)
        .map_err(map_store_error)?;
    let generation = now_ms();
    let headers = resolve_headers(
        update.headers.as_ref(),
        &old_headers,
        vault,
        &update.id,
        generation,
    )?;
    let env = resolve_env(update.env.as_ref(), &old_env, vault, &update.id, generation)?;
    let url_secrets = resolve_url_secrets(
        update.url_secrets.as_ref(),
        &old_url_secrets,
        vault,
        &update.id,
        generation,
    )?;
    validate_groups(
        &current,
        &url,
        &headers.values,
        &env.values,
        &url_secrets.values,
    )?;
    #[cfg(test)]
    super::update_lock::pause_before_transaction(&update.id, &update.name).await;
    let new_references = new_references(
        &old_headers,
        &old_env,
        &old_url_secrets,
        &[&headers.rows, &env.rows, &url_secrets.rows],
    );
    if let Err(error) = put_values(
        &vault.store,
        &new_references,
        &[
            (&headers.rows, &headers.values),
            (&env.rows, &env.values),
            (&url_secrets.rows, &url_secrets.values),
        ],
    ) {
        delete_references(&vault.store, &new_references);
        return Err(error);
    }
    let replacement = McpServerUpdate {
        name: update.name,
        url,
        command,
        args_json,
        headers: headers.rows,
        env: env.rows,
        url_secrets: url_secrets.rows,
    };
    if let Err(error) = store.replace_mcp_server_config(&update.id, &replacement) {
        delete_references(&vault.store, &new_references);
        return Err(map_store_error(error));
    }
    delete_old_references(
        vault,
        &old_headers,
        &old_env,
        &old_url_secrets,
        &replacement,
    );
    if origin_changed {
        super::oauth_store::McpOAuthStore::new(vault, &update.id)
            .map_err(|_| McpRuntimeError::Unavailable)?
            .clear()
            .map_err(|_| McpRuntimeError::Unavailable)?;
    }
    let saved = store
        .load_mcp_server(&update.id)
        .map_err(map_store_error)?
        .ok_or(McpRuntimeError::NotFound)?;
    let definition = definition_from_store(&store, vault, &saved)?;
    manager
        .upsert(definition)
        .await
        .map_err(|_| McpRuntimeError::Unavailable)?;
    crate::mcp_live::sync_server(Path::new(database_path), vault, &update.id, Some(manager));
    Ok(())
}

fn name_is_available(store: &Store, name: &str, id: &str) -> Result<(), McpRuntimeError> {
    let clash = store
        .list_mcp_servers()
        .map_err(map_store_error)?
        .into_iter()
        .any(|server| server.name == name && server.id != id);
    if clash {
        Err(McpRuntimeError::NameTaken)
    } else {
        Ok(())
    }
}

fn server_fields(
    current: &McpServerRecord,
    update: &McpServerUpdateInput,
) -> Result<(String, Option<String>, Option<String>), McpRuntimeError> {
    if current.transport == "http" {
        if update.command.is_some() || update.args.is_some() {
            return Err(McpRuntimeError::TransportChange);
        }
        let url = update.url.clone().unwrap_or_else(|| current.url.clone());
        validate_url(&url)?;
        Ok((url, None, None))
    } else {
        if update.url.is_some() {
            return Err(McpRuntimeError::TransportChange);
        }
        let command = update
            .command
            .clone()
            .or_else(|| current.command.clone())
            .ok_or(McpRuntimeError::InvalidCommand)?;
        let args = update
            .args
            .clone()
            .unwrap_or_else(|| parse_args(current.args_json.as_deref()));
        validate_command(&command)?;
        validate_args(&args)?;
        let json = serde_json::to_string(&args).map_err(|_| McpRuntimeError::Unavailable)?;
        Ok((String::new(), Some(command), Some(json)))
    }
}

fn resolve_headers(
    input: Option<&Vec<McpSecretUpdate>>,
    old: &[McpServerHeaderRecord],
    vault: &SecretVault,
    id: &str,
    generation: i64,
) -> Result<ResolvedSecrets, McpRuntimeError> {
    resolve_group(
        input,
        old.iter()
            .map(|row| (row.header_name.clone(), row.secret_ref.clone()))
            .collect(),
        vault,
        id,
        'h',
        generation,
    )
}

fn resolve_env(
    input: Option<&Vec<McpSecretUpdate>>,
    old: &[McpServerEnvRecord],
    vault: &SecretVault,
    id: &str,
    generation: i64,
) -> Result<ResolvedSecrets, McpRuntimeError> {
    resolve_group(
        input,
        old.iter()
            .map(|row| (row.env_name.clone(), row.secret_ref.clone()))
            .collect(),
        vault,
        id,
        'e',
        generation,
    )
}

fn resolve_url_secrets(
    input: Option<&Vec<McpSecretUpdate>>,
    old: &[McpServerUrlSecretRecord],
    vault: &SecretVault,
    id: &str,
    generation: i64,
) -> Result<ResolvedSecrets, McpRuntimeError> {
    resolve_group(
        input,
        old.iter()
            .map(|row| (row.name.clone(), row.secret_ref.clone()))
            .collect(),
        vault,
        id,
        'u',
        generation,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "The group resolver needs the slot source and reference naming inputs."
)]
fn resolve_group(
    input: Option<&Vec<McpSecretUpdate>>,
    old: Vec<(String, String)>,
    vault: &SecretVault,
    id: &str,
    kind: char,
    generation: i64,
) -> Result<ResolvedSecrets, McpRuntimeError> {
    let Some(input) = input else {
        return load_old(old, vault);
    };
    let mut rows = Vec::new();
    let mut values = Vec::new();
    for (index, item) in input.iter().enumerate() {
        let saved = old
            .iter()
            .find(|(name, _)| same_slot_name(kind, name, &item.name));
        let (reference, value) = match (&item.value, saved) {
            (Some(value), _) => (secret_reference(id, kind, generation, index), value.clone()),
            (None, Some((_, reference))) => (reference.clone(), read_secret(vault, reference)?),
            (None, None) => return Err(McpRuntimeError::SecretMissing),
        };
        rows.push((item.name.clone(), reference));
        values.push((item.name.clone(), value));
    }
    Ok(ResolvedSecrets { rows, values })
}

fn load_old(
    old: Vec<(String, String)>,
    vault: &SecretVault,
) -> Result<ResolvedSecrets, McpRuntimeError> {
    let values = old
        .iter()
        .map(|(name, reference)| Ok((name.clone(), read_secret(vault, reference)?)))
        .collect::<Result<Vec<_>, McpRuntimeError>>()?;
    Ok(ResolvedSecrets { rows: old, values })
}

fn validate_groups(
    current: &McpServerRecord,
    url: &str,
    headers: &[(String, String)],
    env: &[(String, String)],
    url_secrets: &[(String, String)],
) -> Result<(), McpRuntimeError> {
    let header_inputs = headers
        .iter()
        .map(|(name, value)| McpHeaderInput {
            name: name.clone(),
            value: value.clone(),
        })
        .collect::<Vec<_>>();
    let env_inputs = env
        .iter()
        .map(|(name, value)| McpEnvEntryInput {
            name: name.clone(),
            value: value.clone(),
        })
        .collect::<Vec<_>>();
    validate_headers(&header_inputs)?;
    validate_env(&env_inputs)?;
    if current.transport == "http" {
        let url_inputs = url_secrets
            .iter()
            .map(|(name, value)| McpUrlSecretInput {
                name: name.clone(),
                value: value.clone(),
            })
            .collect::<Vec<_>>();
        validate_url_secrets(url, &url_inputs, &header_inputs, &env_inputs)?;
    }
    Ok(())
}
