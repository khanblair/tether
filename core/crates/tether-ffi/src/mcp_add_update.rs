//! Agent-side MCP update orchestration.

use std::collections::HashMap;

use tether_engine::{McpAddOutcome, McpHeaderSpec, McpTestOutcome, McpUpdateRequest};
use tether_mcp::{Secret, StdioServerConfig};
use tether_store::McpServerRecord;
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

use crate::mcp::{
    McpSecretUpdate, McpServerUpdateInput, map_manager_error, update_mcp_server_async,
};
use crate::mcp_add::FfiMcpAdder;

const ENV_NOT_STAGED: &str = "The values were not entered on the approval card";

pub(crate) async fn update(
    adder: &FfiMcpAdder,
    request: McpUpdateRequest,
    tool_call_id: &ToolCallId,
    cancel: CancellationToken,
) -> Result<McpAddOutcome, String> {
    let server = saved_server(adder, &request.name)?;
    let current_address = safe_address(adder, &server)?;
    if request.approved_address.as_deref() != Some(current_address.as_str()) {
        drop(adder.staged.take(tool_call_id.as_str()));
        return Err("The saved server changed after you approved it. Ask again.".to_owned());
    }
    let staged = take_staged(adder, &request, tool_call_id)?;
    let input = build_input(&server, &request, &staged)?;
    update_mcp_server_async(
        &adder.database_path.display().to_string(),
        &adder.vault,
        &adder.manager,
        input,
    )
    .await
    .map_err(|error| error.to_string())?;
    let name = request.rename_to.unwrap_or_else(|| server.name.clone());
    finish_update(adder, &server, &name, cancel).await
}

pub(crate) fn saved_address(adder: &FfiMcpAdder, name: &str) -> Option<String> {
    saved_server(adder, name)
        .ok()
        .and_then(|server| safe_address(adder, &server).ok())
}

fn saved_server(adder: &FfiMcpAdder, name: &str) -> Result<McpServerRecord, String> {
    adder
        .store()?
        .list_mcp_servers()
        .map_err(|_| "MCP server storage is unavailable".to_owned())?
        .into_iter()
        .find(|server| server.name == name)
        .ok_or_else(|| "No MCP server with that name is saved".to_owned())
}

fn safe_address(adder: &FfiMcpAdder, server: &McpServerRecord) -> Result<String, String> {
    if server.transport == "http" {
        return Ok(server.url.clone());
    }
    let store = adder.store()?;
    let env_names = store
        .mcp_server_env(&server.id)
        .map_err(|_| "MCP server storage is unavailable".to_owned())?
        .into_iter()
        .map(|entry| entry.env_name)
        .collect::<Vec<_>>();
    let args = server
        .args_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default();
    Ok(StdioServerConfig {
        name: server.name.clone(),
        command: server.command.clone().unwrap_or_default(),
        args,
        env: env_names
            .into_iter()
            .map(|name| (name, Secret::from_text("")))
            .collect(),
        cwd: None,
    }
    .display_command())
}

fn take_staged(
    adder: &FfiMcpAdder,
    request: &McpUpdateRequest,
    tool_call_id: &ToolCallId,
) -> Result<HashMap<String, String>, String> {
    let names = required_names(request);
    if names.is_empty() {
        if adder.staged.take(tool_call_id.as_str()).is_some() {
            return Err(ENV_NOT_STAGED.to_owned());
        }
        return Ok(HashMap::new());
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
    entries
        .into_iter()
        .map(|(name, secret)| {
            let value = String::from_utf8(secret.expose().to_vec())
                .map_err(|_| ENV_NOT_STAGED.to_owned())?;
            Ok((name, value))
        })
        .collect()
}

fn required_names(request: &McpUpdateRequest) -> Vec<String> {
    let mut names = request
        .secret_headers
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|header| header.name.clone())
        .collect::<Vec<_>>();
    if let Some(url) = &request.url {
        names.extend(url_names(url));
    }
    if let Some(env) = &request.env_names {
        names.extend(env.clone());
    }
    names
}

fn url_names(url: &str) -> Vec<String> {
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

fn build_input(
    server: &McpServerRecord,
    request: &McpUpdateRequest,
    staged: &HashMap<String, String>,
) -> Result<McpServerUpdateInput, String> {
    let headers = request
        .secret_headers
        .as_deref()
        .map(|headers| secret_updates(headers, staged));
    let env = request
        .env_names
        .as_deref()
        .map(|names| plain_updates(names, staged));
    let url_secrets = request
        .url
        .as_deref()
        .map(|url| plain_updates(&url_names(url), staged));
    Ok(McpServerUpdateInput {
        id: server.id.clone(),
        name: request
            .rename_to
            .clone()
            .unwrap_or_else(|| server.name.clone()),
        url: request.url.clone(),
        command: request.command.clone(),
        args: request.args.clone(),
        headers: optional_updates(headers)?,
        env: optional_updates(env)?,
        url_secrets: optional_updates(url_secrets)?,
    })
}

fn optional_updates(
    value: Option<Result<Vec<McpSecretUpdate>, String>>,
) -> Result<Option<Vec<McpSecretUpdate>>, String> {
    value.map_or(Ok(None), |value| value.map(Some))
}

fn secret_updates(
    headers: &[McpHeaderSpec],
    staged: &HashMap<String, String>,
) -> Result<Vec<McpSecretUpdate>, String> {
    headers
        .iter()
        .map(|header| {
            Ok(McpSecretUpdate {
                name: header.name.clone(),
                value: Some(format!(
                    "{}{}",
                    header.prefix,
                    staged
                        .get(&header.name)
                        .ok_or_else(|| ENV_NOT_STAGED.to_owned())?
                )),
            })
        })
        .collect()
}

fn plain_updates(
    names: &[String],
    staged: &HashMap<String, String>,
) -> Result<Vec<McpSecretUpdate>, String> {
    names
        .iter()
        .map(|name| {
            Ok(McpSecretUpdate {
                name: name.clone(),
                value: Some(
                    staged
                        .get(name)
                        .ok_or_else(|| ENV_NOT_STAGED.to_owned())?
                        .clone(),
                ),
            })
        })
        .collect()
}

async fn finish_update(
    adder: &FfiMcpAdder,
    server: &McpServerRecord,
    name: &str,
    cancel: CancellationToken,
) -> Result<McpAddOutcome, String> {
    match adder.manager.test(&server.id, &cancel).await {
        Ok(listing) => Ok(McpAddOutcome {
            server_id: server.id.clone(),
            name: name.to_owned(),
            tool_names: listing.tools.into_iter().map(|tool| tool.name).collect(),
            test: McpTestOutcome::Passed,
        }),
        Err(error) => Ok(McpAddOutcome {
            server_id: server.id.clone(),
            name: name.to_owned(),
            tool_names: Vec::new(),
            test: if error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED) {
                McpTestOutcome::NeedsSignIn
            } else {
                McpTestOutcome::Failed(map_manager_error(error.as_str()).to_string())
            },
        }),
    }
}
