//! Argument parsing and checks for the MCP add tool.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::add::{McpAddRequest, McpAddTarget};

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
    let target = if has_url {
        if raw.args.is_some() || raw.env_names.is_some() {
            return Err("args and env_names are only valid for stdio MCP servers".to_owned());
        }
        let url = raw.url.ok_or("url is missing")?;
        validate_url(&url)?;
        McpAddTarget::Http { url }
    } else {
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
}
fn validate_name(name: &str) -> Result<(), String> {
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

fn validate_url(url: &str) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("url must start with https:// or http://".to_owned());
    }
    if url.chars().count() > 2_048 {
        return Err("url must be at most 2048 characters".to_owned());
    }
    if url.chars().any(|character| {
        character.is_whitespace() || character.is_control() || !character.is_ascii()
    }) {
        return Err(
            "url must be ASCII with no whitespace or control characters. Use punycode or percent-encoding for other characters."
                .to_owned(),
        );
    }
    Ok(())
}
fn validate_command(command: &str) -> Result<(), String> {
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
fn validate_args(args: &[String]) -> Result<(), String> {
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
