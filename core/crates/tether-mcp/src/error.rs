use thiserror::Error;

use crate::oauth::{BearerChallenge, parse_bearer_challenge};
use crate::transport::McpServerConfig;

/// Fixed phrase used to identify an OAuth sign-in requirement.
pub const MCP_SIGN_IN_REQUIRED: &str = "(sign in required)";

/// Errors produced by an MCP client.
#[derive(Debug, Error)]
pub enum McpError {
    /// The server configuration or request was invalid.
    #[error("MCP server {server}: invalid configuration: {message}")]
    InvalidConfig {
        /// Server display name.
        server: String,
        /// Safe error detail.
        message: String,
    },
    /// The server returned an HTTP failure.
    #[error("MCP server {server}: HTTP status {status}")]
    Http {
        /// Server display name.
        server: String,
        /// HTTP status code.
        status: u16,
    },
    /// The server requires OAuth sign-in.
    #[error("MCP server {server}: HTTP status {status} (sign in required)")]
    AuthRequired {
        /// Server display name.
        server: String,
        /// HTTP status code.
        status: u16,
        /// Parsed Bearer challenge.
        challenge: BearerChallenge,
    },
    /// The server returned a malformed protocol message.
    #[error("MCP server {server}: protocol error: {message}")]
    Protocol {
        /// Server display name.
        server: String,
        /// Safe protocol detail.
        message: String,
    },
    /// The request could not be sent or read.
    #[error("MCP server {server}: network error: {message}")]
    Network {
        /// Server display name.
        server: String,
        /// Safe network detail.
        message: String,
    },
    /// The local stdio server could not be launched or used.
    #[error("MCP server {server}: stdio error: {message}")]
    Stdio {
        /// Server display name.
        server: String,
        /// Safe process detail.
        message: String,
    },
    /// The local stdio server exited before answering.
    #[error("MCP server {server} exited: {stderr}")]
    ServerExited {
        /// Server display name.
        server: String,
        /// Bounded stderr tail.
        stderr: String,
    },
    /// The request deadline elapsed.
    #[error("MCP server {server}: request timed out")]
    Timeout {
        /// Server display name.
        server: String,
    },
    /// The server response exceeded the local size limit.
    #[error("MCP server {server}: response is too large")]
    ResponseTooLarge {
        /// Server display name.
        server: String,
    },
    /// The caller cancelled the request.
    #[error("MCP server {server}: cancelled")]
    Cancelled {
        /// Server display name.
        server: String,
    },
}

pub(crate) fn http_error(
    server: &str,
    status: u16,
    headers: &[(String, String)],
    config: Option<&McpServerConfig>,
) -> McpError {
    let no_saved_secret =
        config.is_some_and(|config| config.headers.is_empty() && config.url_secrets.is_empty());
    if no_saved_secret && let Some(challenge) = bearer_challenge(headers) {
        let scope_error = challenge.error.as_deref() == Some("insufficient_scope");
        if status == 401 || (status == 403 && scope_error) {
            return McpError::AuthRequired {
                server: server.to_owned(),
                status,
                challenge,
            };
        }
    }
    McpError::Http {
        server: server.to_owned(),
        status,
    }
}

fn bearer_challenge(headers: &[(String, String)]) -> Option<BearerChallenge> {
    headers.iter().find_map(|(name, value)| {
        name.eq_ignore_ascii_case("www-authenticate")
            .then(|| parse_bearer_challenge(value).ok().flatten())
            .flatten()
    })
}
