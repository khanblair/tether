//! Validation and secret-write helpers for MCP server settings.

use tether_engine::McpApproval;
use tether_secrets::{Secret, SecretRef, SecretStore};
use tether_store::StoreError;

use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpRuntimeError};

pub(crate) const MAX_HEADERS: usize = 8;
pub(crate) const MAX_HEADER_VALUE_BYTES: usize = 4 * 1024;

pub(crate) fn put_headers(
    store: &SecretStore,
    references: &[(String, String)],
    headers: &[McpHeaderInput],
) -> Result<(), McpRuntimeError> {
    for ((_, reference), header) in references.iter().zip(headers) {
        let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
        store
            .put(&secret_ref, &Secret::from_text(&header.value))
            .map_err(|_| McpRuntimeError::Unavailable)?;
    }
    Ok(())
}

pub(crate) fn put_env(
    store: &SecretStore,
    references: &[(String, String)],
    env: &[McpEnvEntryInput],
) -> Result<(), McpRuntimeError> {
    for ((_, reference), entry) in references.iter().zip(env) {
        let secret_ref = SecretRef::new(reference).map_err(|_| McpRuntimeError::Unavailable)?;
        store
            .put(&secret_ref, &Secret::from_text(&entry.value))
            .map_err(|_| McpRuntimeError::Unavailable)?;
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
    let parsed = reqwest::Url::parse(url).map_err(|_| McpRuntimeError::InvalidUrl)?;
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
    if env.len() > MAX_HEADERS {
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

pub(crate) fn map_manager_error(error: &str) -> McpRuntimeError {
    if crate::mcp_stdio::is_linux_required(error) {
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
