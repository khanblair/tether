//! UniFFI controls for MCP servers and their secret-backed headers.

use std::path::Path;
use std::sync::Arc;

use tether_engine::{McpManager, McpToolSetting};
use tether_linux::NetworkPolicy;
use tether_store::Store;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::mcp_types::{
    McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpServerView, McpTestView,
    McpUrlSecretInput,
};

#[path = "mcp_helpers.rs"]
mod helpers;
#[path = "mcp_oauth.rs"]
mod oauth;
#[path = "mcp_oauth_registry.rs"]
pub(crate) mod oauth_registry;
#[path = "mcp_oauth_store.rs"]
pub(crate) mod oauth_store;
#[path = "mcp_ops.rs"]
mod ops;
#[path = "mcp_secrets.rs"]
pub(crate) mod secrets;
#[path = "mcp_support.rs"]
mod support;
#[path = "mcp_update.rs"]
mod update;
#[path = "mcp_update_lock.rs"]
pub(crate) mod update_lock;
pub(crate) use helpers::{now_ms, status_text};
#[cfg(test)]
use ops::{MAX_HEADER_VALUE_BYTES, MAX_HEADERS};
pub(crate) use ops::{
    map_manager_error, map_store_error, parse_approval, put_env, put_headers, put_url_secrets,
    validate_args, validate_command, validate_env, validate_headers, validate_name, validate_url,
    validate_url_secrets,
};
pub(crate) use secrets::{delete_reference, delete_references, secret_reference};
pub(crate) use support::definition_from_store;
use support::server_view;
pub(crate) use support::{
    default_http_factory, manager_from_store, manager_from_store_for_workspace_with_factory,
};
pub(crate) use update::update_mcp_server_async;
pub use update::{McpSecretUpdate, McpServerUpdateInput};

/// Owns saved MCP servers, their manager, and the secret store.
#[derive(uniffi::Object)]
pub struct McpRuntime {
    database_path: String,
    vault: Arc<SecretVault>,
    manager: Arc<McpManager>,
    runtime: tokio::runtime::Runtime,
    oauth_registry: Arc<oauth_registry::OAuthRegistry>,
    pub(crate) oauth_http: Arc<dyn tether_mcp::OAuthHttp>,
    pub(crate) oauth_factory: tether_engine::McpTransportFactory,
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

#[uniffi::export]
impl McpRuntime {
    /// Adds an MCP server and stores header values in the secret store.
    ///
    /// # Errors
    /// Returns a typed validation or storage error.
    pub fn add_mcp_server(
        &self,
        name: &str,
        url: &str,
        headers: Vec<McpHeaderInput>,
        url_secrets: Vec<McpUrlSecretInput>,
    ) -> Result<String, McpRuntimeError> {
        self.add_mcp_server_impl(name, url, headers, url_secrets, true)
    }

    /// Adds a stdio MCP server and stores environment values in the secret store.
    ///
    /// The database keeps an empty URL for stdio rows.
    ///
    /// # Errors
    /// Returns a typed validation or storage error.
    pub fn add_stdio_mcp_server(
        &self,
        name: &str,
        command: &str,
        args: Vec<String>,
        env: Vec<McpEnvEntryInput>,
    ) -> Result<String, McpRuntimeError> {
        self.add_stdio_mcp_server_impl(name, command, args, env, true)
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
            .map(|server| server_view(&store, &self.manager, &self.vault, server))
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
            .map_err(|_| McpRuntimeError::Unavailable)?;
        self.sync_live(id);
        Ok(())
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
            .map_err(|_| McpRuntimeError::Unavailable)?;
        self.sync_live(server_id);
        Ok(())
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
            .map_err(|reason| map_manager_error(&reason))
    }
}

impl McpRuntime {
    #[expect(
        clippy::too_many_arguments,
        reason = "The private add bridge mirrors the UniFFI record inputs."
    )]
    pub(crate) fn add_mcp_server_impl(
        &self,
        name: &str,
        url: &str,
        headers: Vec<McpHeaderInput>,
        url_secrets: Vec<McpUrlSecretInput>,
        sync: bool,
    ) -> Result<String, McpRuntimeError> {
        helpers::add_mcp_server_impl(self, name, url, headers, url_secrets, sync)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The private add bridge mirrors the UniFFI record inputs."
    )]
    pub(crate) fn add_stdio_mcp_server_impl(
        &self,
        name: &str,
        command: &str,
        args: Vec<String>,
        env: Vec<McpEnvEntryInput>,
        sync: bool,
    ) -> Result<String, McpRuntimeError> {
        helpers::add_stdio_mcp_server_impl(self, name, command, args, env, sync)
    }

    fn store(&self) -> Result<Store, McpRuntimeError> {
        Store::open(Path::new(&self.database_path)).map_err(|_| McpRuntimeError::Unavailable)
    }
}

#[cfg(test)]
#[path = "mcp_confirm_tests.rs"]
mod confirm_tests;

#[cfg(test)]
#[path = "mcp_oauth_tests.rs"]
mod oauth_tests;
#[cfg(test)]
#[path = "mcp_secret_rules_tests.rs"]
mod secret_rules_tests;
#[cfg(test)]
#[path = "mcp_settings_tests.rs"]
mod settings_tests;
#[cfg(test)]
#[path = "mcp_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "mcp_update_oauth_tests.rs"]
mod update_oauth_tests;
#[cfg(test)]
#[path = "mcp_update_tests.rs"]
pub(crate) mod update_tests;
