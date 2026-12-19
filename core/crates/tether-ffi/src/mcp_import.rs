//! UniFFI controls for importing pasted MCP configs.

use std::collections::{HashMap, HashSet};

use crate::mcp::McpRuntime;
use crate::mcp::{
    validate_args, validate_command, validate_env, validate_headers, validate_name, validate_url,
    validate_url_secrets,
};
use crate::mcp_import_parse::{ParsedConfig, ParsedServer, ParsedSlot, parse_mcp_config};
use crate::mcp_live::failed_import_result;
use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpUrlSecretInput};

/// One secret slot shown in an MCP import preview.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct McpImportSlot {
    /// Header, environment, or URL slot name.
    pub name: String,
    /// Literal text before a secret value.
    pub prefix: String,
    /// Whether the person must type a value.
    pub needs_value: bool,
}

/// One server in an MCP import preview.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct McpImportServer {
    /// Normalised server name.
    pub name: String,
    /// http or stdio.
    pub transport: String,
    /// URL template or masked command.
    pub address: String,
    /// Header slots without values.
    pub headers: Vec<McpImportSlot>,
    /// Environment slots without values.
    pub env: Vec<McpImportSlot>,
    /// URL secret slots without values.
    pub url_secrets: Vec<McpImportSlot>,
    /// Non-fatal import notes.
    pub notes: Vec<String>,
    /// A problem that keeps this server from importing.
    pub problem: Option<String>,
}

/// The safe preview of a pasted MCP config.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct McpImportPreview {
    /// Servers found in the config.
    pub servers: Vec<McpImportServer>,
    /// Distinct placeholder names that need values.
    pub variables: Vec<String>,
}

/// The result for one imported MCP server.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct McpImportResult {
    /// Normalised server name.
    pub name: String,
    /// Saved server id, when the server was imported.
    pub server_id: Option<String>,
    /// A safe per-server problem.
    pub problem: Option<String>,
}

#[uniffi::export]
impl McpRuntime {
    /// Previews a pasted MCP config without storing its values.
    ///
    /// # Errors
    /// Returns an error for invalid JSON or an unsupported top-level config.
    #[expect(clippy::needless_pass_by_value)]
    pub fn preview_mcp_config(&self, text: String) -> Result<McpImportPreview, McpRuntimeError> {
        let parsed = self.parse_config(&text)?;
        Ok(McpImportPreview {
            servers: parsed.servers.iter().map(preview_server).collect(),
            variables: parsed.variables,
        })
    }

    /// Imports every valid server in a pasted MCP config.
    ///
    /// # Errors
    /// Returns an error for invalid JSON or an unsupported top-level config.
    #[expect(clippy::needless_pass_by_value)]
    pub fn import_mcp_config(
        &self,
        text: String,
        values: Vec<McpEnvEntryInput>,
    ) -> Result<Vec<McpImportResult>, McpRuntimeError> {
        let parsed = self.parse_config(&text)?;
        let values = values
            .into_iter()
            .map(|entry| (entry.name, entry.value))
            .collect();
        Ok(parsed
            .servers
            .iter()
            .map(|server| self.import_server(server, &values))
            .collect())
    }
}

impl McpRuntime {
    fn parse_config(&self, text: &str) -> Result<ParsedConfig, McpRuntimeError> {
        parse_mcp_config(
            text,
            &self
                .list_mcp_servers()?
                .into_iter()
                .map(|server| server.name)
                .collect::<Vec<_>>(),
        )
    }

    fn import_server(
        &self,
        server: &ParsedServer,
        values: &HashMap<String, String>,
    ) -> McpImportResult {
        if let Some(problem) = &server.problem {
            return failed_import_result(server, problem.clone());
        }
        let Some(inputs) = import_inputs(server, values) else {
            return failed_import_result(
                server,
                "missing value for one or more variables".to_owned(),
            );
        };
        let result = if server.transport == "http" {
            self.add_mcp_server_impl(
                &server.name,
                &server.url,
                inputs.headers,
                inputs.url_secrets,
                false,
            )
        } else {
            self.add_stdio_mcp_server_impl(
                &server.name,
                server.command.as_deref().unwrap_or_default(),
                server.args.clone(),
                inputs.env,
                false,
            )
        };
        if let Ok(server_id) = &result {
            self.sync_live(server_id);
        }
        match result {
            Ok(server_id) => McpImportResult {
                name: server.name.clone(),
                server_id: Some(server_id),
                problem: None,
            },
            Err(_) => failed_import_result(server, "server could not be imported".to_owned()),
        }
    }
}

struct ImportInputs {
    headers: Vec<McpHeaderInput>,
    env: Vec<McpEnvEntryInput>,
    url_secrets: Vec<McpUrlSecretInput>,
}

fn import_inputs(server: &ParsedServer, values: &HashMap<String, String>) -> Option<ImportInputs> {
    Some(ImportInputs {
        headers: header_inputs(&server.headers, values)?,
        env: env_inputs(&server.env, values)?,
        url_secrets: url_secret_inputs(&server.url_secrets, values)?,
    })
}

fn header_inputs(
    slots: &[ParsedSlot],
    values: &HashMap<String, String>,
) -> Option<Vec<McpHeaderInput>> {
    slots
        .iter()
        .map(|slot| {
            Some(McpHeaderInput {
                name: slot.name.clone(),
                value: resolve_slot_value(slot, values)?,
            })
        })
        .collect()
}

fn env_inputs(
    slots: &[ParsedSlot],
    values: &HashMap<String, String>,
) -> Option<Vec<McpEnvEntryInput>> {
    slots
        .iter()
        .map(|slot| {
            Some(McpEnvEntryInput {
                name: slot.name.clone(),
                value: resolve_slot_value(slot, values)?,
            })
        })
        .collect()
}

fn url_secret_inputs(
    slots: &[ParsedSlot],
    values: &HashMap<String, String>,
) -> Option<Vec<McpUrlSecretInput>> {
    slots
        .iter()
        .map(|slot| {
            Some(McpUrlSecretInput {
                name: slot.name.clone(),
                value: resolve_slot_value(slot, values)?,
            })
        })
        .collect()
}

fn resolve_slot_value(slot: &ParsedSlot, values: &HashMap<String, String>) -> Option<String> {
    slot.value.clone().or_else(|| {
        slot.variable
            .as_ref()
            .and_then(|variable| values.get(variable))
            .map(|value| format!("{}{}", slot.prefix, value))
    })
}

fn preview_server(server: &ParsedServer) -> McpImportServer {
    McpImportServer {
        name: server.name.clone(),
        transport: server.transport.clone(),
        address: server.address.clone(),
        headers: preview_slots(&server.headers),
        env: preview_slots(&server.env),
        url_secrets: preview_slots(&server.url_secrets),
        notes: server.notes.clone(),
        problem: server.problem.clone(),
    }
}

fn preview_slots(slots: &[ParsedSlot]) -> Vec<McpImportSlot> {
    slots
        .iter()
        .map(|slot| McpImportSlot {
            name: slot.name.clone(),
            prefix: slot.prefix.clone(),
            needs_value: slot.variable.is_some(),
        })
        .collect()
}

pub(crate) fn validate_server(server: &mut ParsedServer) {
    if server.problem.is_some() {
        return;
    }
    let headers = server
        .headers
        .iter()
        .map(|slot| McpHeaderInput {
            name: slot.name.clone(),
            value: slot_value(slot),
        })
        .collect::<Vec<_>>();
    let env = server
        .env
        .iter()
        .map(|slot| McpEnvEntryInput {
            name: slot.name.clone(),
            value: slot_value(slot),
        })
        .collect::<Vec<_>>();
    let url = server
        .url_secrets
        .iter()
        .map(|slot| McpUrlSecretInput {
            name: slot.name.clone(),
            value: "x".to_owned(),
        })
        .collect::<Vec<_>>();
    let result = if server.transport == "http" {
        validate_name(&server.name)
            .and_then(|()| validate_url(&server.url))
            .and_then(|()| validate_headers(&headers))
            .and_then(|()| validate_url_secrets(&server.url, &url, &headers, &env))
    } else {
        validate_name(&server.name)
            .and_then(|()| {
                server
                    .command
                    .as_deref()
                    .ok_or(McpRuntimeError::InvalidCommand)
            })
            .and_then(validate_command)
            .and_then(|()| validate_args(&server.args))
            .and_then(|()| validate_env(&env))
    };
    if let Err(error) = result {
        server.problem = Some(error.to_string());
    }
}

fn slot_value(slot: &ParsedSlot) -> String {
    slot.value
        .clone()
        .unwrap_or_else(|| format!("{}x", slot.prefix))
}

pub(crate) fn display_address(server: &ParsedServer, notes: &mut Vec<String>) -> String {
    if server.transport != "stdio" {
        return redact_url(&server.url, notes);
    }
    let mut parts = server
        .env
        .iter()
        .map(|slot| format!("{}=<secret>", slot.name))
        .collect::<Vec<_>>();
    parts.extend(server.command.iter().cloned());
    parts.extend(server.args.iter().cloned());
    parts.join(" ")
}

fn redact_url(url: &str, notes: &mut Vec<String>) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let query_end = query.find('#').unwrap_or(query.len());
    let (query, fragment) = query.split_at(query_end);
    let mut redacted = false;
    let query = query
        .split('&')
        .map(|part| redact_query_part(part, &mut redacted))
        .collect::<Vec<_>>();
    if redacted {
        notes.push("key in the URL".to_owned());
    }
    format!("{base}?{}{}", query.join("&"), fragment)
}

fn redact_query_part(part: &str, redacted: &mut bool) -> String {
    let Some((name, value)) = part.split_once('=') else {
        return part.to_owned();
    };
    if value.is_empty() || value.contains("${") || !looks_like_key(name) {
        part.to_owned()
    } else {
        *redacted = true;
        format!("{name}=<redacted>")
    }
}

/// Whether a name looks like it holds a key. A query name may be percent-encoded, so
/// `%74oken` is read as `token`.
pub(crate) fn looks_like_key(name: &str) -> bool {
    let lower = crate::mcp_import_name::decode_name(name).to_ascii_lowercase();
    ["key", "token", "secret", "password", "auth"]
        .iter()
        .any(|part| lower.contains(part))
}

pub(crate) fn unique_name(source: &str, used: &mut HashSet<String>) -> String {
    let base = source
        .chars()
        .map(|character| {
            let lower = character.to_ascii_lowercase();
            if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
                lower
            } else {
                '-'
            }
        })
        .collect::<String>();
    let mut base = base.trim_start_matches('-').to_owned();
    if !base.starts_with(|character: char| character.is_ascii_lowercase()) {
        base = format!("server-{base}");
    }
    base.truncate(40);
    if base.is_empty() {
        base.push_str("server");
    }
    let original = base.clone();
    let mut index = 2;
    while used.contains(&base) {
        let suffix = format!("-{index}");
        let keep = 40usize.saturating_sub(suffix.len());
        base = format!(
            "{}{}",
            original.chars().take(keep).collect::<String>(),
            suffix
        );
        index += 1;
    }
    used.insert(base.clone());
    base
}

#[cfg(test)]
#[path = "mcp_import_tests.rs"]
mod tests;
