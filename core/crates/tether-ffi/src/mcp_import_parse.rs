//! Pure parsing for pasted MCP configs.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::mcp_types::McpRuntimeError;

pub(crate) const MAX_IMPORT_BYTES: usize = 256 * 1024;
const MAX_IMPORT_SERVERS: usize = 32;

#[path = "mcp_import_url.rs"]
mod url;

pub(crate) struct ParsedConfig {
    pub(crate) servers: Vec<ParsedServer>,
    pub(crate) variables: Vec<String>,
}

pub(crate) struct ParsedServer {
    pub(crate) name: String,
    pub(crate) transport: String,
    pub(crate) address: String,
    pub(crate) url: String,
    pub(crate) command: Option<String>,
    pub(crate) args: Vec<String>,
    pub(crate) headers: Vec<ParsedSlot>,
    pub(crate) env: Vec<ParsedSlot>,
    pub(crate) url_secrets: Vec<ParsedSlot>,
    pub(crate) notes: Vec<String>,
    pub(crate) problem: Option<String>,
}

pub(crate) struct ParsedSlot {
    pub(crate) name: String,
    pub(crate) prefix: String,
    pub(crate) variable: Option<String>,
    pub(crate) value: Option<String>,
}

pub(crate) fn parse_mcp_config(
    text: &str,
    saved_names: &[String],
) -> Result<ParsedConfig, McpRuntimeError> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err(McpRuntimeError::InvalidConfig);
    }
    let root = serde_json::from_str::<Value>(text).map_err(|_| McpRuntimeError::InvalidConfig)?;
    let root = root.as_object().ok_or(McpRuntimeError::InvalidConfig)?;
    let servers = server_map(root)?;
    if servers.len() > MAX_IMPORT_SERVERS {
        return Err(McpRuntimeError::InvalidConfig);
    }
    let mut used = saved_names.iter().cloned().collect::<HashSet<_>>();
    let mut variables = Vec::new();
    let notes = if root.contains_key("inputs") {
        vec!["inputs ignored: input prompts are not supported".to_owned()]
    } else {
        Vec::new()
    };
    let servers = servers
        .iter()
        .map(|(name, value)| {
            let variable_count = variables.len();
            let server = parse_server(name, value, &notes, &mut used, &mut variables);
            if server.problem.is_some() {
                variables.truncate(variable_count);
            }
            server
        })
        .collect();
    Ok(ParsedConfig { servers, variables })
}

fn server_map(root: &Map<String, Value>) -> Result<&Map<String, Value>, McpRuntimeError> {
    let first = root.get("mcpServers");
    let second = root.get("servers");
    if first.is_some() && second.is_some() {
        return Err(McpRuntimeError::InvalidConfig);
    }
    first
        .or(second)
        .and_then(Value::as_object)
        .ok_or(McpRuntimeError::InvalidConfig)
}

fn parse_server(
    source_name: &str,
    value: &Value,
    global_notes: &[String],
    used: &mut HashSet<String>,
    variables: &mut Vec<String>,
) -> ParsedServer {
    let mut server = blank_server(
        crate::mcp_import::unique_name(source_name, used),
        global_notes,
    );
    let Some(object) = value.as_object() else {
        server.problem = Some("server settings must be an object".to_owned());
        return server;
    };
    unknown_notes(object, &mut server.notes);
    let (transport, transport_problem) = transport_kind(object);
    transport.clone_into(&mut server.transport);
    server.problem = transport_problem.map(str::to_owned);
    if transport == "http" {
        parse_http(object, &mut server, variables);
    } else {
        parse_stdio(object, &mut server, variables);
    }
    crate::mcp_import::validate_server(&mut server);
    let mut address_notes = Vec::new();
    server.address = crate::mcp_import::display_address(&server, &mut address_notes);
    server.notes.extend(address_notes);
    server
}

fn blank_server(name: String, notes: &[String]) -> ParsedServer {
    ParsedServer {
        name,
        transport: "stdio".to_owned(),
        address: String::new(),
        url: String::new(),
        command: None,
        args: Vec::new(),
        headers: Vec::new(),
        env: Vec::new(),
        url_secrets: Vec::new(),
        notes: notes.to_vec(),
        problem: None,
    }
}

fn transport_kind(object: &Map<String, Value>) -> (&'static str, Option<&'static str>) {
    let raw = object
        .get("type")
        .or_else(|| object.get("transport"))
        .and_then(Value::as_str);
    match raw {
        Some("http" | "streamable-http") => ("http", None),
        Some("stdio") => ("stdio", None),
        Some("sse" | "ws") => (
            "http",
            Some("legacy SSE and WebSocket servers are not supported"),
        ),
        Some(_) => ("stdio", Some("MCP transport is not supported")),
        None if object.contains_key("command") => ("stdio", None),
        None if object.contains_key("url") || object.contains_key("serverUrl") => ("http", None),
        None => ("stdio", Some("MCP transport is missing")),
    }
}

fn parse_http(object: &Map<String, Value>, server: &mut ParsedServer, variables: &mut Vec<String>) {
    let Some(value) = object.get("url").or_else(|| object.get("serverUrl")) else {
        set_problem(&mut server.problem, "MCP HTTP server has no URL");
        return;
    };
    let Some(url) = value.as_str() else {
        set_problem(&mut server.problem, "MCP server URL must be a string");
        return;
    };
    server.url = url::parse_url(
        url,
        &mut server.url_secrets,
        &mut server.notes,
        &mut server.problem,
        variables,
    );
    let (headers, problem) = read_slots(
        object.get("headers"),
        "header",
        variables,
        &mut server.notes,
    );
    server.headers = headers;
    if let Some(problem) = problem {
        set_problem(&mut server.problem, &problem);
    }
    let (converted, unstored) = url::convert_query_keys(
        &server.url,
        &mut server.url_secrets,
        &server.headers,
        &server.env,
        &mut server.notes,
    );
    server.url = converted;
    if unstored {
        set_problem(
            &mut server.problem,
            "A key in the URL cannot be stored safely (more than 8 keys, or a value that is too long or not text). Add this server by hand.",
        );
    }
}

fn parse_stdio(
    object: &Map<String, Value>,
    server: &mut ParsedServer,
    variables: &mut Vec<String>,
) {
    match object.get("command").and_then(Value::as_str) {
        Some(command) => server.command = Some(command.to_owned()),
        None if object.contains_key("command") => {
            set_problem(&mut server.problem, "MCP stdio command must be a string");
        }
        None => {}
    }
    if let Some(args) = object.get("args") {
        let Some(args) = args.as_array() else {
            set_problem(&mut server.problem, "MCP stdio args must be an array");
            return;
        };
        if args.iter().all(Value::is_string) {
            server.args = args
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        } else {
            set_problem(&mut server.problem, "MCP stdio args must be strings");
        }
    }
    let (env, problem) = read_slots(
        object.get("env"),
        "environment",
        variables,
        &mut server.notes,
    );
    server.env = env;
    if let Some(problem) = problem {
        set_problem(&mut server.problem, &problem);
    }
}

fn read_slots(
    value: Option<&Value>,
    kind: &str,
    variables: &mut Vec<String>,
    notes: &mut Vec<String>,
) -> (Vec<ParsedSlot>, Option<String>) {
    let Some(value) = value else {
        return (Vec::new(), None);
    };
    let Some(object) = value.as_object() else {
        notes.push(format!("{kind} values ignored: expected an object"));
        return (Vec::new(), Some(format!("{kind} values must be an object")));
    };
    let mut problem = None;
    let slots = object
        .iter()
        .filter_map(|(name, value)| {
            let Some(value) = value.as_str() else {
                notes.push(format!("{kind} {name} ignored: value is not a string"));
                return None;
            };
            match parse_secret(value, name, variables, notes) {
                Ok(slot) => Some(slot),
                Err(reason) => {
                    notes.push(format!("{kind} {name} ignored: {reason}"));
                    problem.get_or_insert(reason);
                    None
                }
            }
        })
        .collect();
    (slots, problem)
}

fn parse_secret(
    value: &str,
    slot_name: &str,
    variables: &mut Vec<String>,
    notes: &mut Vec<String>,
) -> Result<ParsedSlot, String> {
    let placeholders = find_placeholders(value, variables, notes)?;
    match placeholders.as_slice() {
        [] => Ok(ParsedSlot {
            name: slot_name.to_owned(),
            prefix: String::new(),
            variable: None,
            value: Some(value.to_owned()),
        }),
        [placeholder] if placeholder.end == value.len() => Ok(ParsedSlot {
            name: slot_name.to_owned(),
            prefix: value[..placeholder.start].to_owned(),
            variable: Some(placeholder.name.clone()),
            value: None,
        }),
        _ => Err("too complex to import, add it by hand".to_owned()),
    }
}

struct Placeholder {
    start: usize,
    end: usize,
    name: String,
}

fn find_placeholders(
    value: &str,
    variables: &mut Vec<String>,
    notes: &mut Vec<String>,
) -> Result<Vec<Placeholder>, String> {
    let mut found = Vec::new();
    let mut offset = 0;
    while let Some(relative) = value[offset..].find("${") {
        let start = offset + relative;
        let close = value[start + 2..]
            .find('}')
            .ok_or_else(|| "invalid placeholder".to_owned())?
            + start
            + 2;
        let (name, ignored_default) = placeholder_name(&value[start + 2..close])?;
        if ignored_default {
            notes.push(format!("default for {name} was ignored"));
        }
        add_variable(variables, &name);
        found.push(Placeholder {
            start,
            end: close + 1,
            name,
        });
        offset = close + 1;
    }
    Ok(found)
}

fn placeholder_name(raw: &str) -> Result<(String, bool), String> {
    let (raw, ignored) = raw
        .split_once(":-")
        .map_or((raw, false), |(name, _)| (name, true));
    let raw = raw
        .strip_prefix("env:")
        .or_else(|| raw.strip_prefix("input:"))
        .unwrap_or(raw);
    valid_variable(raw)
        .then(|| (raw.to_owned(), ignored))
        .ok_or_else(|| "invalid placeholder name".to_owned())
}

fn valid_variable(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn add_variable(variables: &mut Vec<String>, name: &str) {
    if !variables.iter().any(|known| known == name) {
        variables.push(name.to_owned());
    }
}

fn set_problem(problem: &mut Option<String>, value: &str) {
    if problem.is_none() {
        *problem = Some(value.to_owned());
    }
}

fn unknown_notes(object: &Map<String, Value>, notes: &mut Vec<String>) {
    for key in object.keys().filter(|key| !known_key(key)) {
        let reason = match key.as_str() {
            "oauth" => "OAuth is not supported",
            "cwd" => "working directories are not imported",
            "timeout" => "timeouts are not imported",
            "envFile" => "env files are not imported",
            "disabled" => "disabled state is not imported",
            "alwaysAllow" => "tool permissions are not imported",
            _ => "unknown setting",
        };
        notes.push(format!("{key} ignored: {reason}"));
    }
}

fn known_key(key: &str) -> bool {
    matches!(
        key,
        "type" | "transport" | "url" | "serverUrl" | "headers" | "command" | "args" | "env"
    )
}

#[cfg(test)]
#[path = "mcp_import_parse_tests.rs"]
mod tests;
