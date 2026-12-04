//! UniFFI MCP records and errors.

/// A header supplied while adding an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpHeaderInput {
    /// Header name.
    pub name: String,
    /// Header value. It is written only to the secret store.
    pub value: String,
}

/// An environment value supplied while adding a stdio MCP server.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpEnvEntryInput {
    /// Environment variable name.
    pub name: String,
    /// Environment value. It is written only to the secret store.
    pub value: String,
}

/// One MCP tool shown in server settings.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpToolView {
    /// Server-advertised tool name.
    pub name: String,
    /// Server-provided description.
    pub description: String,
    /// Whether the tool is offered to models.
    pub enabled: bool,
    /// `ask` or `auto`.
    pub approval: String,
}

/// The result of testing an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpTestView {
    /// Names returned by `tools/list`.
    pub tool_names: Vec<String>,
    /// Bounded stderr when a stdio server exits before a response.
    pub stderr_tail: Option<String>,
}

/// One MCP server shown in settings. Header values are never included.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerView {
    /// Stable server id.
    pub id: String,
    /// User-facing server name.
    pub name: String,
    /// Server endpoint.
    pub url: String,
    /// `http` or `stdio`.
    pub transport: String,
    /// Stdio command with secret values masked.
    pub display_command: Option<String>,
    /// Whether the server is enabled.
    pub enabled: bool,
    /// `connected`, `failed`, `disabled`, or `not_tried`.
    pub status: String,
    /// Saved header names only.
    pub header_names: Vec<String>,
    /// Saved stdio environment names only.
    pub env_names: Vec<String>,
    /// Cached server tools and their local settings.
    pub tools: Vec<McpToolView>,
}

/// An MCP settings operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum McpRuntimeError {
    /// The server name is outside the supported form.
    #[error("invalid MCP server name")]
    InvalidName,
    /// The URL is not an HTTPS URL without userinfo.
    #[error("invalid MCP server URL")]
    InvalidUrl,
    /// A stdio command is empty or unsafe.
    #[error("invalid MCP stdio command")]
    InvalidCommand,
    /// A stdio argument list is too large.
    #[error("MCP stdio arguments are too large")]
    ArgumentsTooLong,
    /// More than eight stdio environment entries were supplied.
    #[error("MCP servers support at most 8 environment entries")]
    TooManyEnvironmentEntries,
    /// A stdio environment name is invalid.
    #[error("invalid MCP environment name")]
    InvalidEnvironmentName,
    /// A stdio environment value is too large.
    #[error("MCP environment values are limited to 4 KiB")]
    EnvironmentValueTooLong,
    /// A header name is outside the supported form.
    #[error("invalid MCP header name")]
    InvalidHeaderName,
    /// More than eight headers were supplied.
    #[error("MCP servers support at most 8 headers")]
    TooManyHeaders,
    /// A header value is too large.
    #[error("MCP header values are limited to 4 KiB")]
    HeaderTooLong,
    /// The requested server does not exist.
    #[error("MCP server not found")]
    NotFound,
    /// The approval value is not supported.
    #[error("MCP approval must be ask or auto")]
    InvalidApproval,
    /// The database or secret store is unavailable.
    #[error("MCP server storage is unavailable")]
    Unavailable,
    /// A server test or refresh failed.
    #[error("MCP server test failed: {reason}")]
    TestFailed {
        /// Safe failure detail.
        reason: String,
    },
    /// Linux mode must be installed or repaired before a stdio server can run.
    #[error("Linux mode is required for MCP stdio servers")]
    LinuxModeRequired,
    /// The user must confirm the stdio command before a test or refresh runs it.
    #[error("confirm the MCP command before it runs: {command}")]
    ConfirmationRequired {
        /// The exact command text to show the user, with secret values masked.
        command: String,
    },
}
