//! MCP store and view adapters.

use std::sync::Arc;

use tether_engine::{McpApproval, McpManager, McpServerDefinition, McpToolSetting};
use tether_linux::NetworkPolicy;
use tether_mcp::{
    BearerProvider, CredentialStore, OAuthHttp, ReqwestOAuthHttp, Secret, StdioServerConfig,
    StoredBearer, origin_for_url,
};
use tether_secrets::SecretRef;
use tether_store::{McpServerRecord, Store};

use super::{map_store_error, now_ms, parse_approval, status_text};
use crate::SecretVault;
use crate::mcp::oauth_store::McpOAuthStore;
use crate::mcp_stdio::ProotStdioLauncher;
use crate::mcp_types::{McpRuntimeError, McpServerView, McpToolView};

pub(crate) fn manager_from_store(
    store: &Store,
    vault: &SecretVault,
) -> Result<Arc<McpManager>, McpRuntimeError> {
    let definitions = definitions_from_store(store, vault)?;
    Ok(McpManager::new(definitions))
}

pub(crate) fn manager_from_store_for_workspace(
    store: &Store,
    vault: &SecretVault,
    files_root: &std::path::Path,
    workspace: &std::path::Path,
    network: NetworkPolicy,
) -> Result<Arc<McpManager>, McpRuntimeError> {
    let definitions = definitions_from_store(store, vault)?;
    Ok(McpManager::with_stdio_launcher(
        definitions,
        default_http_factory(),
        Arc::new(ProotStdioLauncher::new(files_root, workspace, network)),
        Some(workspace.to_owned()),
    ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "The session workspace manager needs all store and launcher inputs."
)]
pub(crate) fn manager_from_store_for_workspace_with_factory(
    store: &Store,
    vault: &SecretVault,
    files_root: &std::path::Path,
    workspace: &std::path::Path,
    factory: tether_engine::McpTransportFactory,
    network: Arc<dyn Fn() -> NetworkPolicy + Send + Sync>,
) -> Result<Arc<McpManager>, McpRuntimeError> {
    let definitions = definitions_from_store(store, vault)?;
    Ok(McpManager::with_stdio_launcher(
        definitions,
        factory,
        Arc::new(ProotStdioLauncher::new_with_network(
            files_root, workspace, network,
        )),
        Some(workspace.to_owned()),
    ))
}

fn definitions_from_store(
    store: &Store,
    vault: &SecretVault,
) -> Result<Vec<McpServerDefinition>, McpRuntimeError> {
    let definitions = store
        .list_mcp_servers()
        .map_err(map_store_error)?
        .into_iter()
        .map(|server| definition_from_store(store, vault, &server))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(definitions)
}

pub(crate) fn definition_from_store(
    store: &Store,
    vault: &SecretVault,
    server: &McpServerRecord,
) -> Result<McpServerDefinition, McpRuntimeError> {
    let (headers, headers_missing) = load_secret_headers(store, vault, &server.id)?;
    let (env, env_missing) = load_secret_env(store, vault, &server.id)?;
    let (url_secrets, url_missing) = load_secret_url_secrets(store, vault, &server.id)?;
    let settings = load_tool_settings(store, &server.id)?;
    let bearer = bearer_for_server(vault, server)?;
    Ok(McpServerDefinition {
        id: server.id.clone(),
        name: server.name.clone(),
        url: server.url.clone(),
        enabled: server.enabled,
        stdio: if server.transport == "stdio" {
            Some(StdioServerConfig {
                name: server.name.clone(),
                command: server.command.clone().unwrap_or_default(),
                args: parse_args(server.args_json.as_deref()),
                env,
                cwd: Some("/workspace".into()),
            })
        } else {
            None
        },
        headers,
        url_secrets,
        secrets_missing: headers_missing || env_missing || url_missing,
        bearer,
        tool_settings: settings,
    })
}

fn bearer_for_server(
    vault: &SecretVault,
    server: &McpServerRecord,
) -> Result<Option<Arc<dyn BearerProvider>>, McpRuntimeError> {
    if server.transport != "http" {
        return Ok(None);
    }
    let store =
        Arc::new(McpOAuthStore::new(vault, &server.id).map_err(|_| McpRuntimeError::Unavailable)?);
    if store
        .load()
        .map_err(|_| McpRuntimeError::Unavailable)?
        .is_none()
    {
        return Ok(None);
    }
    let origin = origin_for_url(&server.url).ok_or(McpRuntimeError::InvalidUrl)?;
    let http: Arc<dyn OAuthHttp> =
        Arc::new(ReqwestOAuthHttp::new().map_err(|_| McpRuntimeError::Unavailable)?);
    Ok(Some(Arc::new(StoredBearer::new(
        store as Arc<dyn CredentialStore>,
        http,
        Arc::new(now_ms),
        server.name.clone(),
        origin,
    ))))
}

pub(super) fn server_view(
    store: &Store,
    manager: &McpManager,
    vault: &SecretVault,
    server: McpServerRecord,
) -> Result<McpServerView, McpRuntimeError> {
    let headers = store
        .mcp_server_headers(&server.id)
        .map_err(map_store_error)?;
    let env_names: Vec<String> = store
        .mcp_server_env(&server.id)
        .map_err(map_store_error)?
        .into_iter()
        .map(|entry| entry.env_name)
        .collect();
    let url_secret_names = store
        .mcp_server_url_secrets(&server.id)
        .map_err(map_store_error)?
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    let display_command = display_command(&server, &env_names);
    let command = server.command.clone();
    let args = parse_args(server.args_json.as_deref());
    let tools = server_tools(manager, &server.id);
    let oauth_store =
        McpOAuthStore::new(vault, &server.id).map_err(|_| McpRuntimeError::Unavailable)?;
    let signed_in = oauth_store
        .exists()
        .map_err(|_| McpRuntimeError::Unavailable)?;
    Ok(McpServerView {
        id: server.id.clone(),
        name: server.name,
        url: server.url,
        transport: server.transport,
        display_command,
        command,
        args,
        enabled: server.enabled,
        status: manager
            .status(&server.id)
            .as_ref()
            .map_or_else(|| "not_tried".to_owned(), status_text),
        signed_in,
        header_names: headers
            .into_iter()
            .map(|header| header.header_name)
            .collect(),
        env_names,
        url_secret_names,
        tools,
    })
}

fn load_secret_headers(
    store: &Store,
    vault: &SecretVault,
    server_id: &str,
) -> Result<(Vec<(String, Secret)>, bool), McpRuntimeError> {
    let mut entries = Vec::new();
    let mut missing = false;
    for header in store
        .mcp_server_headers(server_id)
        .map_err(map_store_error)?
    {
        match secret_entry(vault, header.header_name, &header.secret_ref)? {
            Some(entry) => entries.push(entry),
            None => missing = true,
        }
    }
    Ok((entries, missing))
}

fn load_secret_env(
    store: &Store,
    vault: &SecretVault,
    server_id: &str,
) -> Result<(Vec<(String, Secret)>, bool), McpRuntimeError> {
    let mut entries = Vec::new();
    let mut missing = false;
    for entry in store.mcp_server_env(server_id).map_err(map_store_error)? {
        match secret_entry(vault, entry.env_name, &entry.secret_ref)? {
            Some(value) => entries.push(value),
            None => missing = true,
        }
    }
    Ok((entries, missing))
}

fn load_secret_url_secrets(
    store: &Store,
    vault: &SecretVault,
    server_id: &str,
) -> Result<(Vec<(String, Secret)>, bool), McpRuntimeError> {
    let mut entries = Vec::new();
    let mut missing = false;
    for entry in store
        .mcp_server_url_secrets(server_id)
        .map_err(map_store_error)?
    {
        match secret_entry(vault, entry.name, &entry.secret_ref)? {
            Some(value) => entries.push(value),
            None => missing = true,
        }
    }
    Ok((entries, missing))
}

fn secret_entry(
    vault: &SecretVault,
    name: String,
    reference: &str,
) -> Result<Option<(String, Secret)>, McpRuntimeError> {
    let reference = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
    vault
        .store
        .get(&reference)
        .map(|secret| secret.map(|value| (name, value)))
        .map_err(|_| McpRuntimeError::Unavailable)
}

fn load_tool_settings(
    store: &Store,
    server_id: &str,
) -> Result<Vec<McpToolSetting>, McpRuntimeError> {
    Ok(store
        .mcp_tool_settings(server_id)
        .map_err(map_store_error)?
        .into_iter()
        .filter_map(|setting| {
            Some(McpToolSetting {
                tool_name: setting.tool_name,
                enabled: setting.enabled,
                approval: parse_approval(&setting.approval).ok()?,
            })
        })
        .collect())
}

/// Checks that a server exists and that a stdio server's command was confirmed.
///
/// Runs before any test or refresh, so an unconfirmed stdio command never spawns.
///
/// # Errors
/// Returns `NotFound`, `ConfirmationRequired` with the current command, or a storage error.
pub(super) fn confirm_stdio_command(
    store: &Store,
    id: &str,
    confirmed: &str,
) -> Result<(), McpRuntimeError> {
    let server = store
        .load_mcp_server(id)
        .map_err(map_store_error)?
        .ok_or(McpRuntimeError::NotFound)?;
    if server.transport != "stdio" {
        return Ok(());
    }
    let env_names = store
        .mcp_server_env(id)
        .map_err(map_store_error)?
        .into_iter()
        .map(|entry| entry.env_name)
        .collect::<Vec<_>>();
    let command = display_command(&server, &env_names).unwrap_or_default();
    if confirmed == command {
        Ok(())
    } else {
        Err(McpRuntimeError::ConfirmationRequired { command })
    }
}

/// Returns the masked stdio command shown to the user, or `None` for HTTP servers.
pub(super) fn display_command(server: &McpServerRecord, env_names: &[String]) -> Option<String> {
    (server.transport == "stdio").then(|| {
        StdioServerConfig {
            name: server.name.clone(),
            command: server.command.clone().unwrap_or_default(),
            args: parse_args(server.args_json.as_deref()),
            env: env_names
                .iter()
                .map(|name| (name.clone(), Secret::from_text("")))
                .collect(),
            cwd: Some("/workspace".into()),
        }
        .display_command()
    })
}

fn parse_args(args_json: Option<&str>) -> Vec<String> {
    args_json
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

fn server_tools(manager: &McpManager, server_id: &str) -> Vec<McpToolView> {
    manager
        .cached_server_tools()
        .into_iter()
        .filter(|(snapshot, _)| snapshot.id == server_id)
        .map(|(snapshot, tool)| McpToolView {
            name: tool.name.clone(),
            description: tool.description.unwrap_or_default(),
            enabled: snapshot.tool_enabled(&tool.name),
            approval: match snapshot.tool_approval(&tool.name) {
                McpApproval::Ask => "ask".to_owned(),
                McpApproval::Auto => "auto".to_owned(),
            },
        })
        .collect()
}

pub(crate) fn default_http_factory() -> tether_engine::McpTransportFactory {
    Arc::new(|config| {
        tether_mcp::ReqwestMcpTransport::new(&config.name)
            .map(|transport| Arc::new(transport) as Arc<dyn tether_mcp::McpTransport>)
            .map_err(|error| error.to_string())
    })
}
