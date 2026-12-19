//! Secret staging and storage for agent-created MCP servers.

use std::collections::HashSet;

use tether_engine::{McpAddRequest, McpAddTarget, McpHeaderSpec, McpServerAdder};
use tether_mcp::Secret;
use tether_secrets::SecretRef;
use tether_store::McpServerRecord;
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

use crate::mcp::{
    definition_from_store, map_store_error, now_ms, put_headers, put_url_secrets, secret_reference,
    validate_args, validate_command, validate_headers, validate_name, validate_url,
    validate_url_secrets,
};
use crate::mcp_add::FfiMcpAdder;
use crate::mcp_live;
use crate::mcp_staged_env::valid_env_name;
use crate::mcp_types::{McpHeaderInput, McpUrlSecretInput};

const ENV_NOT_STAGED: &str = "The values were not entered on the approval card";

pub(crate) async fn add(
    adder: &FfiMcpAdder,
    request: McpAddRequest,
    tool_call_id: &ToolCallId,
    cancel: CancellationToken,
) -> Result<tether_engine::McpAddOutcome, String> {
    validate_request(&request)?;
    if name_exists(adder, &request.name)? {
        return Err("An MCP server with that name already exists".to_owned());
    }
    if matches!(&request.target, McpAddTarget::Stdio { .. }) && !adder.stdio_available() {
        return Err("Stdio MCP servers need a project session with Linux mode installed on the full build. Ask for an HTTP server, or add this one from Settings.".to_owned());
    }
    let staged = take_staged(adder, &request, tool_call_id)?;
    let (server, references) = create_row(adder, &request)?;
    if let Err(error) = write_secrets(adder, &request, &references, &staged) {
        rollback(adder, &server.id, &references).await;
        return Err(error);
    }
    if let Err(error) = save_references(adder, &request, &server, &references) {
        rollback(adder, &server.id, &references).await;
        return Err(error);
    }
    let definition = match definition(adder, &server) {
        Ok(definition) => definition,
        Err(error) => {
            rollback(adder, &server.id, &references).await;
            return Err(error);
        }
    };
    if let Err(error) = adder.manager.upsert(definition).await {
        rollback(adder, &server.id, &references).await;
        return Err(error);
    }
    mcp_live::sync_server(
        &adder.database_path,
        &adder.vault,
        &server.id,
        Some(&adder.manager),
    );
    adder.test_and_finish(server, references, cancel).await
}

fn validate_request(request: &McpAddRequest) -> Result<(), String> {
    validate_name(&request.name).map_err(|error| error.to_string())?;
    match &request.target {
        McpAddTarget::Http { url, headers } => {
            validate_url(url).map_err(|error| error.to_string())?;
            validate_specs(headers)?;
            let header_inputs = headers
                .iter()
                .map(|header| McpHeaderInput {
                    name: header.name.clone(),
                    value: String::new(),
                })
                .collect::<Vec<_>>();
            validate_headers(&header_inputs).map_err(|error| error.to_string())
        }
        McpAddTarget::Stdio {
            command,
            args,
            env_names,
        } => {
            validate_command(command).map_err(|error| error.to_string())?;
            validate_args(args).map_err(|error| error.to_string())?;
            validate_env_names(env_names)
        }
    }
}

fn validate_specs(headers: &[McpHeaderSpec]) -> Result<(), String> {
    if headers.len() > 8 {
        return Err("MCP servers support at most 8 headers".to_owned());
    }
    let mut names = HashSet::new();
    for header in headers {
        if header.prefix.len() > 64
            || !header
                .prefix
                .bytes()
                .all(|byte| (0x20..=0x7e).contains(&byte))
        {
            return Err("invalid MCP header prefix".to_owned());
        }
        if !names.insert(header.name.to_ascii_lowercase()) {
            return Err("MCP secret names must be unique".to_owned());
        }
    }
    Ok(())
}

fn validate_env_names(names: &[String]) -> Result<(), String> {
    if names.len() > 16 {
        return Err("MCP servers support at most 16 environment entries".to_owned());
    }
    let mut seen = HashSet::new();
    for name in names {
        if !valid_env_name(name) {
            return Err("invalid MCP environment name".to_owned());
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err("MCP environment names must not repeat".to_owned());
        }
    }
    Ok(())
}

fn name_exists(adder: &FfiMcpAdder, name: &str) -> Result<bool, String> {
    Ok(adder
        .store()?
        .list_mcp_servers()
        .map_err(|error| map_store_error(error).to_string())?
        .into_iter()
        .any(|server| server.name == name))
}

fn take_staged(
    adder: &FfiMcpAdder,
    request: &McpAddRequest,
    tool_call_id: &ToolCallId,
) -> Result<Vec<(String, String)>, String> {
    let names = required_names(request);
    if names.is_empty() {
        if adder.staged.take(tool_call_id.as_str()).is_some() {
            return Err(ENV_NOT_STAGED.to_owned());
        }
        return Ok(Vec::new());
    }
    let Some(entries) = adder.staged.take(tool_call_id.as_str()) else {
        return Err(ENV_NOT_STAGED.to_owned());
    };
    if entries.len() != names.len()
        || names
            .iter()
            .any(|name| !entries.iter().any(|(staged, _)| staged == name))
    {
        return Err(ENV_NOT_STAGED.to_owned());
    }
    names
        .into_iter()
        .map(|name| {
            let (_, secret) = entries
                .iter()
                .find(|(staged, _)| staged == &name)
                .ok_or_else(|| ENV_NOT_STAGED.to_owned())?;
            let value = String::from_utf8(secret.expose().to_vec())
                .map_err(|_| "MCP secret storage is unavailable".to_owned())?;
            Ok((name, value))
        })
        .collect()
}

fn required_names(request: &McpAddRequest) -> Vec<String> {
    match &request.target {
        McpAddTarget::Http { url, headers } => {
            let mut names = headers
                .iter()
                .map(|header| header.name.clone())
                .collect::<Vec<_>>();
            names.extend(url_placeholder_names(url));
            names
        }
        McpAddTarget::Stdio { env_names, .. } => env_names.clone(),
    }
}

fn url_placeholder_names(url: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = url;
    while let Some(start) = rest.find("${") {
        let Some(end) = rest[start + 2..].find('}') else {
            break;
        };
        let end = start + 2 + end;
        let name = &rest[start + 2..end];
        if !names.iter().any(|seen| seen == name) {
            names.push(name.to_owned());
        }
        rest = &rest[end + 1..];
    }
    names
}

fn create_row(
    adder: &FfiMcpAdder,
    request: &McpAddRequest,
) -> Result<(McpServerRecord, Vec<(String, String)>), String> {
    let store = adder.store()?;
    match &request.target {
        McpAddTarget::Http { url, headers } => {
            let server = store
                .create_mcp_server(&request.name, url, true, now_ms())
                .map_err(|error| map_store_error(error).to_string())?;
            let mut references = header_references(&server.id, headers);
            references.extend(url_references(&server.id, url));
            Ok((server, references))
        }
        McpAddTarget::Stdio {
            command,
            args,
            env_names,
        } => {
            let args_json = serde_json::to_string(args)
                .map_err(|_| "MCP stdio arguments could not be stored".to_owned())?;
            let server = store
                .create_stdio_mcp_server(&request.name, command, &args_json, true, now_ms())
                .map_err(|error| map_store_error(error).to_string())?;
            let references = env_references(&server.id, env_names);
            Ok((server, references))
        }
    }
}

fn header_references(id: &str, headers: &[McpHeaderSpec]) -> Vec<(String, String)> {
    headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            (
                header.name.clone(),
                secret_reference(id, 'h', now_ms(), index),
            )
        })
        .collect()
}

fn url_references(id: &str, url: &str) -> Vec<(String, String)> {
    url_placeholder_names(url)
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, secret_reference(id, 'u', now_ms(), index)))
        .collect()
}

fn env_references(id: &str, names: &[String]) -> Vec<(String, String)> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), secret_reference(id, 'e', now_ms(), index)))
        .collect()
}

fn write_secrets(
    adder: &FfiMcpAdder,
    request: &McpAddRequest,
    references: &[(String, String)],
    staged: &[(String, String)],
) -> Result<(), String> {
    match &request.target {
        McpAddTarget::Http { url, headers } => {
            write_http_secrets(adder, url, headers, references, staged)
        }
        McpAddTarget::Stdio { env_names, .. } => {
            write_stdio_secrets(adder, env_names, references, staged)
        }
    }
}

fn write_http_secrets(
    adder: &FfiMcpAdder,
    url: &str,
    headers: &[McpHeaderSpec],
    references: &[(String, String)],
    staged: &[(String, String)],
) -> Result<(), String> {
    let header_values = headers
        .iter()
        .map(|header| {
            let value = staged_value(staged, &header.name)?;
            Ok(McpHeaderInput {
                name: header.name.clone(),
                value: format!("{}{}", header.prefix, value),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let url_values = url_placeholder_names(url)
        .into_iter()
        .map(|name| {
            Ok(McpUrlSecretInput {
                name: name.clone(),
                value: staged_value(staged, &name)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    validate_headers(&header_values).map_err(|error| error.to_string())?;
    validate_url_secrets(url, &url_values, &header_values, &[])
        .map_err(|error| error.to_string())?;
    let header_refs = &references[..headers.len()];
    let url_refs = &references[headers.len()..];
    put_headers(&adder.vault.store, header_refs, &header_values)
        .map_err(|error| error.to_string())?;
    if let Err(error) = put_url_secrets(&adder.vault.store, url_refs, &url_values) {
        let refs = references
            .iter()
            .map(|(_, reference)| reference.clone())
            .collect::<Vec<_>>();
        crate::mcp::delete_references(&adder.vault.store, &refs);
        return Err(error.to_string());
    }
    Ok(())
}

fn write_stdio_secrets(
    adder: &FfiMcpAdder,
    env_names: &[String],
    references: &[(String, String)],
    staged: &[(String, String)],
) -> Result<(), String> {
    for ((_, reference), name) in references.iter().zip(env_names) {
        let value = staged_value(staged, name)?;
        let secret_ref = SecretRef::new(reference)
            .map_err(|_| "MCP secret storage is unavailable".to_owned())?;
        adder
            .vault
            .store
            .put(&secret_ref, &Secret::from_text(&value))
            .map_err(|_| "MCP secret storage is unavailable".to_owned())?;
    }
    Ok(())
}

fn staged_value(staged: &[(String, String)], name: &str) -> Result<String, String> {
    staged
        .iter()
        .find(|(staged_name, _)| staged_name == name)
        .map(|(_, value)| value.clone())
        .ok_or_else(|| ENV_NOT_STAGED.to_owned())
}

fn save_references(
    adder: &FfiMcpAdder,
    request: &McpAddRequest,
    server: &McpServerRecord,
    references: &[(String, String)],
) -> Result<(), String> {
    let mut store = adder.store()?;
    match &request.target {
        McpAddTarget::Http { headers, .. } => {
            store
                .replace_mcp_server_headers(&server.id, &references[..headers.len()])
                .map_err(|error| map_store_error(error).to_string())?;
            store
                .replace_mcp_server_url_secrets(&server.id, &references[headers.len()..])
                .map_err(|error| map_store_error(error).to_string())
        }
        McpAddTarget::Stdio { .. } => store
            .replace_mcp_server_env(&server.id, references)
            .map_err(|error| map_store_error(error).to_string()),
    }
}

fn definition(
    adder: &FfiMcpAdder,
    server: &McpServerRecord,
) -> Result<tether_engine::McpServerDefinition, String> {
    let store = adder.store()?;
    definition_from_store(&store, &adder.vault, server).map_err(|error| error.to_string())
}

async fn rollback(adder: &FfiMcpAdder, id: &str, references: &[(String, String)]) {
    let names = references
        .iter()
        .map(|(_, reference)| reference.clone())
        .collect::<Vec<_>>();
    crate::mcp::delete_references(&adder.vault.store, &names);
    if let Ok(store) = adder.store() {
        drop(store.delete_mcp_server(id));
    }
    drop(adder.manager.remove(id).await);
    mcp_live::sync_server(&adder.database_path, &adder.vault, id, Some(&adder.manager));
}
