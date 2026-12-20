//! Parsing and execution for MCP server updates.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value};
use tether_mcp::StdioServerConfig;
use tether_providers::ToolSpec;

use super::add::{
    McpHeaderSpec, McpServerAdder, McpTestOutcome, SAVED_NEEDS_SIGN_IN_TEXT, SECRET_ERROR,
    format_card, parse_object,
};
use super::add_validate::{validate_args, validate_command, validate_name};
use crate::permissions::Effect;
use crate::tool_loop::{ExecuteContext, PreparedCall, ToolOutput};

pub(super) const UPDATE_TOOL: &str = "mcp_update_server";
const UPDATE_SCHEMA: &str = r#"{"type":"object","properties":{"name":{"type":"string"},"rename_to":{"type":"string"},"url":{"type":"string"},"command":{"type":"string"},"args":{"type":"array","items":{"type":"string"}},"env_names":{"type":"array","items":{"type":"string"}},"secret_headers":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"prefix":{"type":"string"}},"required":["name"],"additionalProperties":false}}},"required":["name"],"additionalProperties":false}"#;

/// A request to update one saved MCP server.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpUpdateRequest {
    /// The saved server name.
    pub name: String,
    /// The safe saved address shown on the approval card.
    #[serde(default)]
    pub approved_address: Option<String>,
    /// A replacement saved name.
    pub rename_to: Option<String>,
    /// A replacement HTTP URL template.
    pub url: Option<String>,
    /// A replacement stdio command.
    pub command: Option<String>,
    /// Replacement stdio arguments.
    pub args: Option<Vec<String>>,
    /// Replacement secret-backed headers.
    pub secret_headers: Option<Vec<McpHeaderSpec>>,
    /// Replacement environment names.
    pub env_names: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUpdate {
    name: String,
    rename_to: Option<String>,
    url: Option<String>,
    command: Option<String>,
    args: Option<Vec<String>>,
    secret_headers: Option<Vec<Value>>,
    env_names: Option<Vec<String>>,
}

/// Returns the provider contract for MCP updates.
#[must_use]
pub(super) fn update_spec() -> ToolSpec {
    ToolSpec {
        name: UPDATE_TOOL.to_owned(),
        description: "Update a saved MCP server by name. For a local server send command and args together. Read the official docs for the exact header name and scheme. Prefer a header or environment variable over a key in the URL. A server that needs sign in is added without a key, and the person signs in from Settings. Send secret names only, never pasted keys. A pasted key is in the chat history, so the person may want to rotate it. Map Authorization: \"Bearer ${API_KEY}\" to header Authorization with prefix \"Bearer \".".to_owned(),
        input_schema_json: UPDATE_SCHEMA.to_owned(),
    }
}

pub(super) fn prepare_update(
    adder: &Arc<dyn McpServerAdder>,
    args_json: &str,
) -> Result<PreparedCall, String> {
    let mut request = parse_request(&parse_object(args_json)?)?;
    let saved = adder
        .saved_address(&request.name)
        .ok_or_else(|| "No MCP server with that name is saved".to_owned())?;
    let target = update_target(&request, &saved);
    request.approved_address = Some(saved);
    Ok(PreparedCall {
        tool: UPDATE_TOOL.to_owned(),
        effect: Effect::McpAdd,
        target,
        executor: None,
        payload: serde_json::to_value(request)
            .map_err(|_| "MCP update payload is invalid".to_owned())?,
    })
}

pub(super) async fn run_update(
    adder: &Arc<dyn McpServerAdder>,
    payload: Value,
    context: ExecuteContext<'_>,
) -> Result<ToolOutput, String> {
    let request: McpUpdateRequest =
        serde_json::from_value(payload).map_err(|_| "MCP update payload is invalid".to_owned())?;
    let outcome = adder
        .update_server(request, context.tool_call_id, context.cancel)
        .await?;
    let test = match &outcome.test {
        McpTestOutcome::Passed => "test passed".to_owned(),
        McpTestOutcome::NeedsSignIn => {
            return Ok(ToolOutput {
                text: SAVED_NEEDS_SIGN_IN_TEXT.to_owned(),
            });
        }
        McpTestOutcome::Failed(reason) => format!("test failed: {reason}"),
    };
    Ok(ToolOutput {
        text: format!("MCP server \"{}\" was updated; {test}.", outcome.name),
    })
}

fn parse_request(object: &Map<String, Value>) -> Result<McpUpdateRequest, String> {
    let raw: RawUpdate =
        serde_json::from_value(Value::Object(object.clone())).map_err(|error| error.to_string())?;
    validate_name(&raw.name)?;
    validate_update_fields(&raw)?;
    let headers_present = raw.secret_headers.is_some();
    let headers = parse_update_headers(&raw)?;
    validate_update_groups(&raw, headers.as_deref())?;
    ensure_update_changes(&raw, headers_present)?;
    Ok(McpUpdateRequest {
        name: raw.name,
        approved_address: None,
        rename_to: raw.rename_to,
        url: raw.url,
        command: raw.command,
        args: raw.args,
        secret_headers: headers,
        env_names: raw.env_names,
    })
}

fn validate_update_fields(raw: &RawUpdate) -> Result<(), String> {
    if let Some(rename_to) = &raw.rename_to {
        validate_name(rename_to)?;
    }
    if raw.url.is_some() && (raw.command.is_some() || raw.args.is_some()) {
        return Err("provide url or command and args, not both".to_owned());
    }
    if raw.command.is_some() != raw.args.is_some() {
        return Err(
            "provide command and args together, with an empty args list when there are none"
                .to_owned(),
        );
    }
    if let Some(command) = &raw.command {
        validate_command(command)?;
    }
    if let Some(args) = &raw.args {
        validate_args(args)?;
    }
    Ok(())
}

fn parse_update_headers(raw: &RawUpdate) -> Result<Option<Vec<McpHeaderSpec>>, String> {
    raw.secret_headers
        .as_ref()
        .map(|headers| parse_headers(headers.clone()))
        .transpose()
}

fn validate_update_groups(
    raw: &RawUpdate,
    headers: Option<&[McpHeaderSpec]>,
) -> Result<(), String> {
    if let Some(env_names) = &raw.env_names {
        validate_env_names(env_names)?;
    }
    if let Some(url) = &raw.url {
        super::add_validate::validate_url(url)?;
    }
    validate_secret_names(
        raw.url.as_deref(),
        headers.unwrap_or_default(),
        raw.env_names.as_deref().unwrap_or_default(),
    )
}

fn ensure_update_changes(raw: &RawUpdate, headers_present: bool) -> Result<(), String> {
    if raw.rename_to.is_none()
        && raw.url.is_none()
        && raw.command.is_none()
        && raw.args.is_none()
        && !headers_present
        && raw.env_names.is_none()
    {
        return Err("MCP update changes nothing".to_owned());
    }
    Ok(())
}

fn parse_headers(raw: Vec<Value>) -> Result<Vec<McpHeaderSpec>, String> {
    raw.into_iter()
        .map(|value| {
            let object = value.as_object().ok_or_else(|| SECRET_ERROR.to_owned())?;
            if object.keys().any(|key| key != "name" && key != "prefix") {
                return Err(SECRET_ERROR.to_owned());
            }
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "secret_headers items need a name".to_owned())?;
            let prefix = object.get("prefix").map_or(Ok(String::new()), |value| {
                value
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "prefix must be a string".to_owned())
            })?;
            super::add_validate::validate_header_spec(name, &prefix)?;
            Ok(McpHeaderSpec {
                name: name.to_owned(),
                prefix,
            })
        })
        .collect()
}

fn validate_secret_names(
    url: Option<&str>,
    headers: &[McpHeaderSpec],
    env_names: &[String],
) -> Result<(), String> {
    if headers.len() > 8 {
        return Err("secret_headers must contain at most 8 entries".to_owned());
    }
    let mut names = std::collections::HashSet::new();
    for header in headers {
        insert_secret_name(&mut names, &header.name)?;
    }
    for name in env_names {
        insert_secret_name(&mut names, name)?;
    }
    if let Some(url) = url {
        for name in super::add_validate::placeholder_names(url)? {
            insert_secret_name(&mut names, &name)?;
        }
    }
    Ok(())
}

fn insert_secret_name(
    names: &mut std::collections::HashSet<String>,
    name: &str,
) -> Result<(), String> {
    names
        .insert(name.to_ascii_lowercase())
        .then_some(())
        .ok_or_else(|| "secret names must be unique across groups".to_owned())
}

fn validate_env_names(names: &[String]) -> Result<(), String> {
    if names.len() > 16 {
        return Err("env_names must contain at most 16 entries".to_owned());
    }
    let mut seen = std::collections::HashSet::new();
    for name in names {
        if !super::add_validate::valid_env_name(name) {
            return Err("invalid environment name".to_owned());
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err("env_names must not contain duplicates".to_owned());
        }
    }
    Ok(())
}

fn update_target(request: &McpUpdateRequest, saved: &str) -> String {
    let address = request.url.clone().or_else(|| {
        request.command.as_ref().map(|command| {
            StdioServerConfig {
                name: request.name.clone(),
                command: command.clone(),
                args: request.args.clone().unwrap_or_default(),
                env: Vec::new(),
                cwd: None,
            }
            .display_command()
        })
    });
    let address = address.unwrap_or_else(|| format!("address unchanged, {saved}"));
    let rename = request
        .rename_to
        .as_ref()
        .map_or(String::new(), |name| format!(" (rename to {name})"));
    let first_line = format!("update {}{rename}: {address}", request.name);
    format_card(
        &first_line,
        request.secret_headers.as_deref().unwrap_or_default(),
        request.env_names.as_deref().unwrap_or_default(),
        &request
            .url
            .as_deref()
            .map_or(Ok(Vec::new()), super::add_validate::placeholder_names),
    )
}
