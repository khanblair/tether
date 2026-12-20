//! Validation and secret-write helpers for MCP server settings.

use std::collections::HashSet;
use tether_engine::McpApproval;

use tether_secrets::{Secret, SecretRef, SecretStore};
use tether_store::StoreError;

use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpRuntimeError, McpUrlSecretInput};

pub(crate) const MAX_HEADERS: usize = 8;
pub(crate) const MAX_HEADER_VALUE_BYTES: usize = 4 * 1024;

pub(crate) fn put_headers(
    store: &SecretStore,
    references: &[(String, String)],
    headers: &[McpHeaderInput],
) -> Result<(), McpRuntimeError> {
    let mut written = Vec::new();
    for ((_, reference), header) in references.iter().zip(headers) {
        let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
        if store
            .put(&secret_ref, &Secret::from_text(&header.value))
            .is_err()
        {
            crate::mcp::secrets::delete_references(store, &written);
            return Err(McpRuntimeError::Unavailable);
        }
        written.push(reference.clone());
    }
    Ok(())
}

pub(crate) fn put_env(
    store: &SecretStore,
    references: &[(String, String)],
    env: &[McpEnvEntryInput],
) -> Result<(), McpRuntimeError> {
    let mut written = Vec::new();
    for ((_, reference), entry) in references.iter().zip(env) {
        let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
        if store
            .put(&secret_ref, &Secret::from_text(&entry.value))
            .is_err()
        {
            crate::mcp::secrets::delete_references(store, &written);
            return Err(McpRuntimeError::Unavailable);
        }
        written.push(reference.clone());
    }
    Ok(())
}

pub(crate) fn put_url_secrets(
    store: &SecretStore,
    references: &[(String, String)],
    secrets: &[McpUrlSecretInput],
) -> Result<(), McpRuntimeError> {
    let mut written = Vec::new();
    for ((_, reference), secret) in references.iter().zip(secrets) {
        let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
        if store
            .put(&secret_ref, &Secret::from_text(&secret.value))
            .is_err()
        {
            crate::mcp::secrets::delete_references(store, &written);
            return Err(McpRuntimeError::Unavailable);
        }
        written.push(reference.clone());
    }
    Ok(())
}

pub(crate) fn validate_name(name: &str) -> Result<(), McpRuntimeError> {
    let valid = (1..=40).contains(&name.len())
        && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    valid.then_some(()).ok_or(McpRuntimeError::InvalidName)
}

pub(crate) fn validate_url(url: &str) -> Result<(), McpRuntimeError> {
    let filled = replace_placeholders(url)?;
    let parsed = reqwest::Url::parse(&filled).map_err(|_| McpRuntimeError::InvalidUrl)?;
    (parsed.scheme() == "https"
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none())
    .then_some(())
    .ok_or(McpRuntimeError::InvalidUrl)
}

pub(crate) fn validate_headers(headers: &[McpHeaderInput]) -> Result<(), McpRuntimeError> {
    if headers.len() > MAX_HEADERS {
        return Err(McpRuntimeError::TooManyHeaders);
    }
    for header in headers {
        if !(1..=64).contains(&header.name.len())
            || !header
                .name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(McpRuntimeError::InvalidHeaderName);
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
        .contains(&header.name.to_ascii_lowercase().as_str())
        {
            return Err(McpRuntimeError::HeaderDenied);
        }
        if header.value.len() > MAX_HEADER_VALUE_BYTES {
            return Err(McpRuntimeError::HeaderTooLong);
        }
    }
    Ok(())
}

pub(crate) fn validate_command(command: &str) -> Result<(), McpRuntimeError> {
    (!command.is_empty() && !command.contains('\0'))
        .then_some(())
        .ok_or(McpRuntimeError::InvalidCommand)
}

pub(crate) fn validate_args(args: &[String]) -> Result<(), McpRuntimeError> {
    let bytes = args.iter().map(String::len).sum::<usize>();
    (bytes <= 64 * 1024)
        .then_some(())
        .ok_or(McpRuntimeError::ArgumentsTooLong)
}

pub(crate) fn validate_env(env: &[McpEnvEntryInput]) -> Result<(), McpRuntimeError> {
    if env.len() > 16 {
        return Err(McpRuntimeError::TooManyEnvironmentEntries);
    }
    for entry in env {
        let mut bytes = entry.name.bytes();
        let valid = bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid {
            return Err(McpRuntimeError::InvalidEnvironmentName);
        }
        if entry.value.len() > MAX_HEADER_VALUE_BYTES {
            return Err(McpRuntimeError::EnvironmentValueTooLong);
        }
    }
    Ok(())
}

pub(crate) fn validate_url_secrets(
    url: &str,
    secrets: &[McpUrlSecretInput],
    headers: &[McpHeaderInput],
    env: &[McpEnvEntryInput],
) -> Result<(), McpRuntimeError> {
    let placeholders = placeholder_names(url)?;
    if placeholders.len() != secrets.len()
        || !secrets
            .iter()
            .all(|secret| placeholders.contains(&secret.name))
    {
        return Err(McpRuntimeError::UrlSecretMismatch);
    }
    let mut names = HashSet::new();
    for name in headers.iter().map(|value| &value.name) {
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(McpRuntimeError::DuplicateSecretName);
        }
    }
    for name in env.iter().map(|value| &value.name) {
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(McpRuntimeError::DuplicateSecretName);
        }
    }
    for secret in secrets {
        if !names.insert(secret.name.to_ascii_lowercase()) {
            return Err(McpRuntimeError::DuplicateSecretName);
        }
        if !valid_env_name(&secret.name) {
            return Err(McpRuntimeError::InvalidUrlSecretName);
        }
        if secret.value.is_empty()
            || secret.value.len() > MAX_HEADER_VALUE_BYTES
            || secret.value.chars().any(char::is_control)
        {
            return Err(McpRuntimeError::InvalidUrlSecretValue);
        }
    }
    Ok(())
}

fn valid_env_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn replace_placeholders(url: &str) -> Result<String, McpRuntimeError> {
    let names = placeholder_names(url)?;
    let mut result = url.to_owned();
    for name in names {
        result = result.replace(&format!("${{{name}}}"), "x");
    }
    Ok(result)
}

fn placeholder_names(url: &str) -> Result<HashSet<String>, McpRuntimeError> {
    let authority_start = url.find("://").map_or(0, |index| index + 3);
    let authority_end = url[authority_start..]
        .find(['/', '?', '#'])
        .map_or(url.len(), |index| authority_start + index);
    let mut names = HashSet::new();
    let mut rest = url;
    while let Some(start) = rest.find("${") {
        let close = rest[start + 2..]
            .find('}')
            .ok_or(McpRuntimeError::InvalidUrl)?
            + start
            + 2;
        let name = &rest[start + 2..close];
        if !valid_env_name(name) || name.len() > 64 {
            return Err(McpRuntimeError::InvalidUrl);
        }
        let absolute = url.len() - rest.len() + start;
        if (authority_start..authority_end).contains(&absolute) {
            return Err(McpRuntimeError::InvalidUrl);
        }
        names.insert(name.to_owned());
        rest = &rest[close + 1..];
    }
    if names.len() > 8 {
        return Err(McpRuntimeError::InvalidUrl);
    }
    Ok(names)
}

pub(crate) fn map_manager_error(error: &str) -> McpRuntimeError {
    if error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED) || error.contains("needs sign in") {
        McpRuntimeError::TestFailed {
            reason: "The MCP server needs sign in. Open Settings, MCP servers, and tap Sign in."
                .to_owned(),
        }
    } else if error.contains("HTTP status 401") || error.contains("HTTP status 403") {
        McpRuntimeError::Unauthorized
    } else if error.contains("A saved key is missing") {
        McpRuntimeError::SecretMissing
    } else if crate::mcp_stdio::is_linux_required(error) {
        McpRuntimeError::LinuxModeRequired
    } else {
        McpRuntimeError::TestFailed {
            reason: error.to_owned(),
        }
    }
}

pub(crate) fn parse_approval(value: &str) -> Result<McpApproval, McpRuntimeError> {
    match value {
        "ask" => Ok(McpApproval::Ask),
        "auto" => Ok(McpApproval::Auto),
        _ => Err(McpRuntimeError::InvalidApproval),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as a map_err callback, which passes the error by value"
)]
pub(crate) fn map_store_error(error: StoreError) -> McpRuntimeError {
    if matches!(error, StoreError::MissingMcpServer) {
        McpRuntimeError::NotFound
    } else {
        McpRuntimeError::Unavailable
    }
}
