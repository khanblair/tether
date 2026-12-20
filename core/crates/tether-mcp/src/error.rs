use thiserror::Error;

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
