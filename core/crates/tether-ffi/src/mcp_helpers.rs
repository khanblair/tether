//! Small path and clock helpers for the MCP runtime.

use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tether_engine::McpServerStatus;
use tether_linux::NetworkPolicy;
use tether_mcp::CredentialStore;
use tether_secrets::SecretRef;
use tether_store::Store;

use super::oauth_store::McpOAuthStore;
use super::{
    McpRuntime, definition_from_store, delete_reference, delete_references, manager_from_store,
    map_manager_error, map_store_error, put_env, put_headers, put_url_secrets, secret_reference,
    validate_args, validate_command, validate_env, validate_headers, validate_name, validate_url,
    validate_url_secrets,
};
use crate::SecretVault;
use crate::app_paths::files_root;
use crate::mcp_types::McpRuntimeError;
use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpUrlSecretInput};

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

pub(crate) fn status_text(status: &McpServerStatus) -> String {
    match status {
        McpServerStatus::Connected => "connected".to_owned(),
        McpServerStatus::Failed(_) => "failed".to_owned(),
        McpServerStatus::NeedsSignIn => "needs_sign_in".to_owned(),
        McpServerStatus::Disabled => "disabled".to_owned(),
        McpServerStatus::NotTried => "not_tried".to_owned(),
    }
}

#[uniffi::export]
impl McpRuntime {
    /// Removes an MCP server and its secret-backed values.
    ///
    /// # Errors
    /// Returns `NotFound` or a storage error.
    pub fn remove_mcp_server(&self, id: &str) -> Result<(), McpRuntimeError> {
        let store = self.store()?;
        let headers = store.mcp_server_headers(id).map_err(map_store_error)?;
        let env = store.mcp_server_env(id).map_err(map_store_error)?;
        let url_secrets = store.mcp_server_url_secrets(id).map_err(map_store_error)?;
        if store
            .load_mcp_server(id)
            .map_err(map_store_error)?
            .is_none()
        {
            return Err(McpRuntimeError::NotFound);
        }
        self.runtime
            .block_on(self.manager.remove(id))
            .map_err(|_| McpRuntimeError::Unavailable)?;
        for header in headers {
            let reference =
                SecretRef::new(&header.secret_ref).map_err(|_| McpRuntimeError::Unavailable)?;
            self.vault
                .store
                .delete(&reference)
                .map_err(|_| McpRuntimeError::Unavailable)?;
        }
        for entry in env {
            delete_reference(&self.vault.store, &entry.secret_ref)?;
        }
        for entry in url_secrets {
            delete_reference(&self.vault.store, &entry.secret_ref)?;
        }
        McpOAuthStore::new(&self.vault, id)
            .map_err(|_| McpRuntimeError::Unavailable)?
            .clear()
            .map_err(|_| McpRuntimeError::Unavailable)?;
        store.delete_mcp_server(id).map_err(map_store_error)?;
        self.sync_live(id);
        Ok(())
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "Settings HTTP add keeps row, vault, and manager updates ordered."
)]
#[expect(
    clippy::too_many_arguments,
    reason = "The HTTP add helper mirrors the saved server inputs."
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "The helper forwards owned values to the store and vault."
)]
pub(super) fn add_mcp_server_impl(
    runtime: &McpRuntime,
    name: &str,
    url: &str,
    headers: Vec<McpHeaderInput>,
    url_secrets: Vec<McpUrlSecretInput>,
    sync: bool,
) -> Result<String, McpRuntimeError> {
    validate_name(name)?;
    validate_url(url)?;
    validate_headers(&headers)?;
    validate_url_secrets(url, &url_secrets, &headers, &[])?;
    let mut store = runtime.store()?;
    let server = store
        .create_mcp_server(name, url, true, now_ms())
        .map_err(map_store_error)?;
    let references = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            (
                header.name.clone(),
                secret_reference(&server.id, 'h', now_ms(), index),
            )
        })
        .collect::<Vec<_>>();
    if let Err(error) = put_headers(&runtime.vault.store, &references, &headers) {
        drop(store.delete_mcp_server(&server.id));
        return Err(error);
    }
    let url_references = url_secrets
        .iter()
        .enumerate()
        .map(|(index, secret)| {
            (
                secret.name.clone(),
                secret_reference(&server.id, 'u', now_ms(), index),
            )
        })
        .collect::<Vec<_>>();
    if let Err(error) = put_url_secrets(&runtime.vault.store, &url_references, &url_secrets) {
        delete_references(
            &runtime.vault.store,
            &references
                .iter()
                .map(|(_, reference)| reference.clone())
                .collect::<Vec<_>>(),
        );
        drop(store.delete_mcp_server(&server.id));
        return Err(error);
    }
    store
        .replace_mcp_server_headers(&server.id, &references)
        .map_err(map_store_error)?;
    store
        .replace_mcp_server_url_secrets(&server.id, &url_references)
        .map_err(map_store_error)?;
    let definition = definition_from_store(&store, &runtime.vault, &server)?;
    runtime
        .runtime
        .block_on(runtime.manager.upsert(definition))
        .map_err(|_| McpRuntimeError::Unavailable)?;
    if sync {
        runtime.sync_live(&server.id);
    }
    Ok(server.id)
}

#[expect(
    clippy::too_many_arguments,
    reason = "The stdio add helper mirrors the saved server inputs."
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "The helper forwards owned values to the store and vault."
)]
pub(super) fn add_stdio_mcp_server_impl(
    runtime: &McpRuntime,
    name: &str,
    command: &str,
    args: Vec<String>,
    env: Vec<McpEnvEntryInput>,
    sync: bool,
) -> Result<String, McpRuntimeError> {
    validate_name(name)?;
    validate_command(command)?;
    validate_args(&args)?;
    validate_env(&env)?;
    let mut store = runtime.store()?;
    let args_json = serde_json::to_string(&args).map_err(|_| McpRuntimeError::Unavailable)?;
    let server = store
        .create_stdio_mcp_server(name, command, &args_json, true, now_ms())
        .map_err(map_store_error)?;
    let references = env
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            (
                entry.name.clone(),
                secret_reference(&server.id, 'e', now_ms(), index),
            )
        })
        .collect::<Vec<_>>();
    if let Err(error) = put_env(&runtime.vault.store, &references, &env) {
        drop(store.delete_mcp_server(&server.id));
        return Err(error);
    }
    store
        .replace_mcp_server_env(&server.id, &references)
        .map_err(map_store_error)?;
    let definition = definition_from_store(&store, &runtime.vault, &server)?;
    runtime
        .runtime
        .block_on(runtime.manager.upsert(definition))
        .map_err(|error| map_manager_error(&error))?;
    if sync {
        runtime.sync_live(&server.id);
    }
    Ok(server.id)
}

impl McpRuntime {
    pub(crate) fn sync_live(&self, id: &str) {
        self.runtime.block_on(async {
            crate::mcp_live::sync_server(
                Path::new(&self.database_path),
                &self.vault,
                id,
                Some(&self.manager),
            );
        });
    }

    pub(super) fn new_with_manager(
        database_path: &str,
        vault: Arc<SecretVault>,
        workspace: Option<&Path>,
        network: NetworkPolicy,
    ) -> Result<Arc<Self>, McpRuntimeError> {
        let store =
            Store::open(Path::new(database_path)).map_err(|_| McpRuntimeError::Unavailable)?;
        let manager = workspace.map_or_else(
            || manager_from_store(&store, &vault),
            |workspace| {
                super::support::manager_from_store_for_workspace(
                    &store,
                    &vault,
                    &files_root(Path::new(database_path)),
                    workspace,
                    network,
                )
            },
        )?;
        crate::mcp_live::register(Path::new(database_path), &manager);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| McpRuntimeError::Unavailable)?;
        let oauth_http = tether_mcp::ReqwestOAuthHttp::new()
            .map(|http| Arc::new(http) as Arc<dyn tether_mcp::OAuthHttp>)
            .map_err(|_| McpRuntimeError::Unavailable)?;
        Ok(Arc::new(Self {
            database_path: database_path.to_owned(),
            vault,
            manager,
            runtime,
            oauth_registry: Arc::new(crate::mcp::oauth_registry::OAuthRegistry::new()),
            oauth_http,
            oauth_factory: super::support::default_http_factory(),
        }))
    }
}
