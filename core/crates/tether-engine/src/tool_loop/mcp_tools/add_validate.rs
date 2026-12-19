//! Argument parsing and checks for the MCP add tool.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::add::{McpAddRequest, McpAddTarget, McpHeaderSpec, SECRET_ERROR};

pub(super) fn parse_request(object: &Map<String, Value>) -> Result<McpAddRequest, String> {
    let raw: RawAdd =
        serde_json::from_value(Value::Object(object.clone())).map_err(|error| error.to_string())?;
    let name = raw.name;
    validate_name(&name)?;
    let has_url = raw.url.is_some();
    let has_command = raw.command.is_some();
    if has_url == has_command {
        return Err("provide exactly one of url or command".to_owned());
    }
    let headers = parse_headers(raw.secret_headers)?;
    let target = if has_url {
        if raw.args.is_some() || raw.env_names.is_some() {
            return Err("args and env_names are only valid for stdio MCP servers".to_owned());
        }
        let url = raw.url.ok_or("url is missing")?;
        validate_url(&url)?;
        validate_secret_names(&url, &headers, &[])?;
        McpAddTarget::Http { url, headers }
    } else {
        if !headers.is_empty() {
            return Err("secret_headers are only valid for HTTP MCP servers".to_owned());
        }
        let command = raw.command.ok_or("command is missing")?;
        validate_command(&command)?;
        let args = raw.args.unwrap_or_default();
        let env_names = raw.env_names.unwrap_or_default();
        validate_args(&args)?;
        validate_env_names(&env_names)?;
        McpAddTarget::Stdio {
            command,
            args,
            env_names,
        }
    };
    Ok(McpAddRequest { name, target })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAdd {
    name: String,
    url: Option<String>,
    command: Option<String>,
    args: Option<Vec<String>>,
    env_names: Option<Vec<String>>,
    secret_headers: Option<Vec<Value>>,
}

fn parse_headers(raw: Option<Vec<Value>>) -> Result<Vec<McpHeaderSpec>, String> {
    raw.unwrap_or_default()
        .into_iter()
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
            validate_header_spec(name, &prefix)?;
            Ok(McpHeaderSpec {
                name: name.to_owned(),
                prefix,
            })
        })
        .collect()
}

pub(super) fn validate_header_spec(name: &str, prefix: &str) -> Result<(), String> {
    if !(1..=64).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("invalid secret header name".to_owned());
    }
    if [
        "host",
        "content-length",
        "transfer-encoding",
        "connection",
        "accept",
        "content-type",
        "mcp-session-id",
        "mcp-protocol-version",
    ]
    .contains(&name.to_ascii_lowercase().as_str())
    {
        return Err("secret header name is reserved".to_owned());
    }
    if prefix.len() > 64 || !prefix.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return Err(
            "secret header prefix must be printable ASCII and at most 64 characters".to_owned(),
        );
    }
    Ok(())
}

fn validate_secret_names(
    url: &str,
    headers: &[McpHeaderSpec],
    env_names: &[String],
) -> Result<(), String> {
    if headers.len() > 8 {
        return Err("secret_headers must contain at most 8 entries".to_owned());
    }
    let mut names = HashSet::new();
    for header in headers {
        if !names.insert(header.name.to_ascii_lowercase()) {
            return Err("secret names must not repeat".to_owned());
        }
    }
    for name in env_names {
        if !names.insert(name.to_ascii_lowercase()) {
            return Err("secret names must be unique across groups".to_owned());
        }
    }
    for name in placeholder_names(url)? {
        if !names.insert(name.to_ascii_lowercase()) {
            return Err("secret names must be unique across groups".to_owned());
        }
    }
    Ok(())
}
pub(super) fn validate_name(name: &str) -> Result<(), String> {
    let chars = name.chars().collect::<Vec<_>>();
    if !(1..=40).contains(&chars.len())
        || !chars[0].is_ascii_lowercase()
        || !chars[1..].iter().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || *character == '-'
        })
    {
        return Err("name must be 1 to 40 characters, start with a lowercase letter, and use lowercase letters, digits, or -".to_owned());
    }
    Ok(())
}
/// True for characters that are invisible or reorder text, so they could make a card lie.
fn is_deceptive(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{2029}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

pub(super) fn validate_url(url: &str) -> Result<(), String> {
    let replaced = replace_placeholders(url)?;
    if !(replaced.starts_with("https://") || replaced.starts_with("http://")) {
        return Err("url must start with https:// or http://".to_owned());
    }
    if replaced.chars().count() > 2_048 {
        return Err("url must be at most 2048 characters".to_owned());
    }
    if replaced.chars().any(|character| {
        character.is_whitespace() || character.is_control() || !character.is_ascii()
    }) {
        return Err(
            "url must be ASCII with no whitespace or control characters. Use punycode or percent-encoding for other characters."
                .to_owned(),
        );
    }
    Ok(())
}

fn replace_placeholders(url: &str) -> Result<String, String> {
    let authority_start = url.find("://").map_or(0, |index| index + 3);
    let authority_end = url[authority_start..]
        .find(['/', '?', '#'])
        .map_or(url.len(), |index| authority_start + index);
    let mut output = String::with_capacity(url.len());
    let mut cursor = 0;
    let mut names = HashSet::new();
    while let Some(relative) = url[cursor..].find("${") {
        let start = cursor + relative;
        let close = url[start + 2..]
            .find('}')
            .map_or(usize::MAX, |index| start + 2 + index);
        if close == usize::MAX {
            return Err("url contains a stray ${".to_owned());
        }
        let name = &url[start + 2..close];
        if !valid_placeholder_name(name)
            || start < authority_start
            || (authority_start..authority_end).contains(&start)
        {
            return Err("url placeholders must be valid and outside the host".to_owned());
        }
        names.insert(name.to_owned());
        if names.len() > 8 {
            return Err("url supports at most 8 secret placeholders".to_owned());
        }
        output.push_str(&url[cursor..start]);
        output.push('x');
        cursor = close + 1;
    }
    output.push_str(&url[cursor..]);
    Ok(output)
}

fn valid_placeholder_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 64
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn placeholder_names(url: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = url[cursor..].find("${") {
        let start = cursor + relative;
        let close = url[start + 2..]
            .find('}')
            .map_or(usize::MAX, |index| start + 2 + index);
        if close == usize::MAX {
            return Err("url contains a stray ${".to_owned());
        }
        let name = &url[start + 2..close];
        if !valid_placeholder_name(name) {
            return Err("url placeholders must be valid and outside the host".to_owned());
        }
        if !names.iter().any(|seen| seen == name) {
            names.push(name.to_owned());
        }
        cursor = close + 1;
    }
    Ok(names)
}

pub(super) fn valid_env_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
pub(super) fn validate_command(command: &str) -> Result<(), String> {
    if command.is_empty() || command.chars().count() > 256 {
        return Err("command must be 1 to 256 characters".to_owned());
    }
    if command
        .chars()
        .any(|character| character.is_control() || is_deceptive(character))
    {
        return Err("command must not contain control or invisible characters".to_owned());
    }
    Ok(())
}
pub(super) fn validate_args(args: &[String]) -> Result<(), String> {
    if args.len() > 64 {
        return Err("args must contain at most 64 entries".to_owned());
    }
    if args
        .iter()
        .any(|arg| arg.chars().count() > 4_096 || arg.contains('\0'))
    {
        return Err("each arg must be at most 4096 characters and must not contain NUL".to_owned());
    }
    if args.iter().any(|arg| arg.chars().any(is_deceptive)) {
        return Err("args must not contain invisible or direction-changing characters".to_owned());
    }
    Ok(())
}
fn validate_env_names(names: &[String]) -> Result<(), String> {
    if names.len() > 16 {
        return Err("env_names must contain at most 16 entries".to_owned());
    }
    let mut seen = HashSet::new();
    for name in names {
        let valid = !name.is_empty()
            && name.chars().count() <= 128
            && name
                .chars()
                .enumerate()
                .all(|(index, character)| match index {
                    0 => character.is_ascii_alphabetic() || character == '_',
                    _ => character.is_ascii_alphanumeric() || character == '_',
                });
        if !valid {
            return Err(
                "each env_name must match [A-Za-z_][A-Za-z0-9_]* and be 1 to 128 characters"
                    .to_owned(),
            );
        }
        if !seen.insert(name) {
            return Err("env_names must not contain duplicates".to_owned());
        }
    }
    Ok(())
}
