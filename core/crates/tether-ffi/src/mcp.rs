//! UniFFI controls for MCP servers and their secret-backed headers.

use std::path::Path;
use std::sync::Arc;

use tether_engine::{McpManager, McpServerStatus, McpToolSetting};
use tether_linux::NetworkPolicy;
use tether_secrets::SecretRef;
use tether_store::Store;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::app_paths::files_root;
use crate::mcp_types::{
    McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpServerView, McpTestView,
};

#[path = "mcp_helpers.rs"]
mod helpers;
#[path = "mcp_ops.rs"]
mod ops;
#[path = "mcp_support.rs"]
mod support;
pub(crate) use helpers::now_ms;
#[cfg(test)]
use ops::{MAX_HEADER_VALUE_BYTES, MAX_HEADERS};
pub(crate) use ops::{
    map_manager_error, map_store_error, parse_approval, put_env, put_headers, validate_args,
    validate_command, validate_env, validate_headers, validate_name, validate_url,
};
pub(crate) use support::definition_from_store;
use support::server_view;
pub(crate) use support::{
    default_http_factory, manager_from_store, manager_from_store_for_workspace_with_factory,
};

/// Owns saved MCP servers, their manager, and the secret store.
#[derive(uniffi::Object)]
pub struct McpRuntime {
    database_path: String,
    vault: Arc<SecretVault>,
    manager: Arc<McpManager>,
    runtime: tokio::runtime::Runtime,
}

impl Drop for McpRuntime {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            drop(self.runtime.block_on(self.manager.shutdown()));
        }
    }
}

#[uniffi::export]
impl McpRuntime {
    /// Opens MCP settings and starts its async runtime.
    ///
    /// # Errors
    /// Returns an error when the database or runtime cannot start.
    #[uniffi::constructor]
    pub fn new(database_path: &str, vault: Arc<SecretVault>) -> Result<Arc<Self>, McpRuntimeError> {
        Self::new_with_manager(database_path, vault, None, NetworkPolicy::Off)
    }

    /// Opens MCP settings with Linux stdio servers bound to one project workspace.
    ///
    /// # Errors
    /// Returns an error when the database, runtime, or workspace cannot start.
    #[uniffi::constructor(name = "with_workspace")]
    pub fn new_with_workspace(
        database_path: &str,
        vault: Arc<SecretVault>,
        workspace: &str,
        network_allowed: bool,
    ) -> Result<Arc<Self>, McpRuntimeError> {
        Self::new_with_manager(
            database_path,
            vault,
            Some(Path::new(workspace)),
            if network_allowed {
                NetworkPolicy::On
            } else {
                NetworkPolicy::Off
            },
        )
    }
}

impl McpRuntime {
    fn new_with_manager(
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
                support::manager_from_store_for_workspace(
                    &store,
                    &vault,
                    &files_root(Path::new(database_path)),
                    workspace,
                    network,
                )
            },
        )?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| McpRuntimeError::Unavailable)?;
        Ok(Arc::new(Self {
            database_path: database_path.to_owned(),
            vault,
            manager,
            runtime,
        }))
    }
}

#[uniffi::export]
impl McpRuntime {
    /// Adds an MCP server and stores header values in the secret store.
    ///
    /// # Errors
    /// Returns a typed validation or storage error.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned values for record lists"
    )]
    pub fn add_mcp_server(
        &self,
        name: &str,
        url: &str,
        headers: Vec<McpHeaderInput>,
    ) -> Result<String, McpRuntimeError> {
        validate_name(name)?;
        validate_url(url)?;
        validate_headers(&headers)?;
        let mut store = self.store()?;
        let server = store
            .create_mcp_server(name, url, true, now_ms())
            .map_err(map_store_error)?;
        let references = headers
            .iter()
            .enumerate()
            .map(|(index, header)| (header.name.clone(), format!("mcp-{}-{index}", server.id)))
            .collect::<Vec<_>>();
        if let Err(error) = put_headers(&self.vault.store, &references, &headers) {
            drop(store.delete_mcp_server(&server.id));
            return Err(error);
        }
        store
            .replace_mcp_server_headers(&server.id, &references)
            .map_err(map_store_error)?;
        let definition = definition_from_store(&store, &self.vault, &server)?;
        self.runtime
            .block_on(self.manager.upsert(definition))
            .map_err(|_| McpRuntimeError::Unavailable)?;
        Ok(server.id)
    }

    /// Adds a stdio MCP server and stores environment values in the secret store.
    ///
    /// The database keeps an empty URL for stdio rows.
    ///
    /// # Errors
    /// Returns a typed validation or storage error.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned values for record lists"
    )]
    pub fn add_stdio_mcp_server(
        &self,
        name: &str,
        command: &str,
        args: Vec<String>,
        env: Vec<McpEnvEntryInput>,
    ) -> Result<String, McpRuntimeError> {
        validate_name(name)?;
        validate_command(command)?;
        validate_args(&args)?;
        validate_env(&env)?;
        let mut store = self.store()?;
        let args_json = serde_json::to_string(&args).map_err(|_| McpRuntimeError::Unavailable)?;
        let server = store
            .create_stdio_mcp_server(name, command, &args_json, true, now_ms())
            .map_err(map_store_error)?;
        let references = env
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.name.clone(), format!("mcp-{}-env-{index}", server.id)))
            .collect::<Vec<_>>();
        if let Err(error) = put_env(&self.vault.store, &references, &env) {
            drop(store.delete_mcp_server(&server.id));
            return Err(error);
        }
        store
            .replace_mcp_server_env(&server.id, &references)
            .map_err(map_store_error)?;
        let definition = definition_from_store(&store, &self.vault, &server)?;
        self.runtime
            .block_on(self.manager.upsert(definition))
            .map_err(|error| map_manager_error(&error))?;
        Ok(server.id)
    }

    /// Removes an MCP server and its secret-backed headers.
    ///
    /// # Errors
    /// Returns `NotFound` or a storage error.
    pub fn remove_mcp_server(&self, id: &str) -> Result<(), McpRuntimeError> {
        let store = self.store()?;
        let headers = store.mcp_server_headers(id).map_err(map_store_error)?;
        let env = store.mcp_server_env(id).map_err(map_store_error)?;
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
            self.vault
                .store
                .delete(
                    &SecretRef::new(&header.secret_ref)
                        .map_err(|_| McpRuntimeError::Unavailable)?,
                )
                .map_err(|_| McpRuntimeError::Unavailable)?;
        }
        for entry in env {
            self.vault
                .store
                .delete(
                    &SecretRef::new(&entry.secret_ref).map_err(|_| McpRuntimeError::Unavailable)?,
                )
                .map_err(|_| McpRuntimeError::Unavailable)?;
        }
        store.delete_mcp_server(id).map_err(map_store_error)
    }

    /// Lists MCP servers without returning header values.
    ///
    /// # Errors
    /// Returns an error when storage cannot be read.
    pub fn list_mcp_servers(&self) -> Result<Vec<McpServerView>, McpRuntimeError> {
        let store = self.store()?;
        store
            .list_mcp_servers()
            .map_err(map_store_error)?
            .into_iter()
            .map(|server| server_view(&store, &self.manager, server))
            .collect()
    }

    /// Connects to a server and reports its advertised tool count.
    ///
    /// A stdio server runs only when `confirmed_command` equals its shown command.
    ///
    /// # Errors
    /// Returns `ConfirmationRequired` when the command is not confirmed, or the
    /// safe connection failure when the test cannot complete.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned strings across the boundary"
    )]
    pub fn test_mcp_server(
        &self,
        id: &str,
        confirmed_command: String,
    ) -> Result<u32, McpRuntimeError> {
        support::confirm_stdio_command(&self.store()?, id, &confirmed_command)?;
        let listing = self
            .runtime
            .block_on(self.manager.test(id, &CancellationToken::new()))
            .map_err(|reason| map_manager_error(&reason))?;
        u32::try_from(listing.tools.len()).map_err(|_| McpRuntimeError::Unavailable)
    }

    /// Tests one server and returns tool names without exposing secret values.
    ///
    /// A stdio server runs only when `confirmed_command` equals its shown command.
    ///
    /// # Errors
    /// Returns `ConfirmationRequired`, a typed connection, Linux mode, or storage error.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned strings across the boundary"
    )]
    pub fn test_mcp_server_details(
        &self,
        id: &str,
        confirmed_command: String,
    ) -> Result<McpTestView, McpRuntimeError> {
        support::confirm_stdio_command(&self.store()?, id, &confirmed_command)?;
        let listing = self
            .runtime
            .block_on(self.manager.test(id, &CancellationToken::new()))
            .map_err(|reason| map_manager_error(&reason))?;
        Ok(McpTestView {
            tool_names: listing.tools.into_iter().map(|tool| tool.name).collect(),
            stderr_tail: None,
        })
    }

    /// Enables or disables one MCP server.
    ///
    /// # Errors
    /// Returns `NotFound` or an update error.
    pub fn set_mcp_server_enabled(&self, id: &str, enabled: bool) -> Result<(), McpRuntimeError> {
        self.store()?
            .set_mcp_server_enabled(id, enabled)
            .map_err(map_store_error)?;
        self.runtime
            .block_on(self.manager.set_enabled(id, enabled))
            .map_err(|_| McpRuntimeError::Unavailable)
    }

    /// Saves one MCP tool's enabled and approval settings.
    ///
    /// # Errors
    /// Returns `NotFound`, invalid approval, or a storage error.
    pub fn set_mcp_tool(
        &self,
        server_id: &str,
        tool: String,
        enabled: bool,
        approval: &str,
    ) -> Result<(), McpRuntimeError> {
        let parsed = parse_approval(approval)?;
        self.store()?
            .set_mcp_tool_setting(server_id, &tool, enabled, approval)
            .map_err(map_store_error)?;
        self.runtime
            .block_on(self.manager.set_tool_setting(
                server_id,
                McpToolSetting {
                    tool_name: tool,
                    enabled,
                    approval: parsed,
                },
            ))
            .map_err(|_| McpRuntimeError::Unavailable)
    }

    /// Refreshes one server's cached tools.
    ///
    /// A stdio server runs only when `confirmed_command` equals its shown command.
    ///
    /// # Errors
    /// Returns `NotFound`, `ConfirmationRequired`, connection, or protocol failure.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned strings across the boundary"
    )]
    pub fn refresh_mcp_tools(
        &self,
        id: &str,
        confirmed_command: String,
    ) -> Result<(), McpRuntimeError> {
        support::confirm_stdio_command(&self.store()?, id, &confirmed_command)?;
        self.runtime
            .block_on(self.manager.refresh(id, &CancellationToken::new()))
            .map(|_| ())
            .map_err(|reason| McpRuntimeError::TestFailed { reason })
    }
}

impl McpRuntime {
    fn store(&self) -> Result<Store, McpRuntimeError> {
        Store::open(Path::new(&self.database_path)).map_err(|_| McpRuntimeError::Unavailable)
    }
}

pub(crate) fn status_text(status: &McpServerStatus) -> String {
    match status {
        McpServerStatus::Connected => "connected".to_owned(),
        McpServerStatus::Failed(_) => "failed".to_owned(),
        McpServerStatus::Disabled => "disabled".to_owned(),
        McpServerStatus::NotTried => "not_tried".to_owned(),
    }
}

#[cfg(test)]
#[path = "mcp_confirm_tests.rs"]
mod confirm_tests;

#[cfg(test)]
#[path = "mcp_tests.rs"]
mod tests;
