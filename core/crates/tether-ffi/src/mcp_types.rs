//! UniFFI MCP records and errors.

/// A header supplied while adding an MCP server.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpHeaderInput {
    /// Header name.
    pub name: String,
    /// Header value. It is written only to the secret store.
    pub value: String,
}

impl std::fmt::Debug for McpHeaderInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpHeaderInput")
            .field("name", &self.name)
            .field("value", &"<secret>")
            .finish()
    }
}

/// An environment value supplied while adding a stdio MCP server.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpEnvEntryInput {
    /// Environment variable name.
    pub name: String,
    /// Environment value. It is written only to the secret store.
    pub value: String,
}

impl std::fmt::Debug for McpEnvEntryInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpEnvEntryInput")
            .field("name", &self.name)
            .field("value", &"<secret>")
            .finish()
    }
}

/// A URL placeholder and its secret value.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpUrlSecretInput {
    /// Placeholder name.
    pub name: String,
    /// Secret value. It is written only to the secret store.
    pub value: String,
}

impl std::fmt::Debug for McpUrlSecretInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpUrlSecretInput")
            .field("name", &self.name)
            .field("value", &"<secret>")
            .finish()
    }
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
    /// Saved stdio command without secret values.
    pub command: Option<String>,
    /// Saved stdio arguments.
    pub args: Vec<String>,
    /// Whether the server is enabled.
    pub enabled: bool,
    /// `connected`, `failed`, `needs_sign_in`, `disabled`, or `not_tried`.
    pub status: String,
    /// Whether an OAuth credential exists.
    pub signed_in: bool,
    /// Saved header names only.
    pub header_names: Vec<String>,
    /// Saved stdio environment names only.
    pub env_names: Vec<String>,
    /// Saved URL placeholder names only.
    pub url_secret_names: Vec<String>,
    /// Cached server tools and their local settings.
    pub tools: Vec<McpToolView>,
}

/// An MCP settings operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum McpRuntimeError {
    /// The pasted MCP config is not a supported JSON config.
    #[error("invalid MCP config")]
    InvalidConfig,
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
    /// More than sixteen stdio environment entries were supplied.
    #[error("MCP servers support at most 16 environment entries")]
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
    /// A header is reserved for MCP protocol use.
    #[error("MCP header name is reserved")]
    HeaderDenied,
    /// A URL secret name is invalid.
    #[error("invalid MCP URL secret name")]
    InvalidUrlSecretName,
    /// A URL secret value is invalid.
    #[error("invalid MCP URL secret value")]
    InvalidUrlSecretValue,
    /// A secret name is used in more than one group.
    #[error("MCP secret names must be unique")]
    DuplicateSecretName,
    /// URL placeholders and URL secret names differ.
    #[error("MCP URL placeholders and secrets do not match")]
    UrlSecretMismatch,
    /// A saved secret is absent from the vault.
    #[error("A saved key is missing. Edit the server and enter it again.")]
    SecretMissing,
    /// The server rejected its credentials.
    #[error("The server refused the credentials. Check the key.")]
    Unauthorized,
    /// An edit attempted to change the server transport.
    #[error("MCP server transport cannot change")]
    TransportChange,
    /// The requested name is already used by another server.
    #[error("An MCP server with that name already exists")]
    NameTaken,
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
    /// OAuth sign-in failed.
    #[error("MCP sign-in failed")]
    SignInFailed,
    /// OAuth sign-in was cancelled.
    #[error("MCP sign-in was cancelled")]
    SignInCancelled,
    /// OAuth sign-in timed out.
    #[error("MCP sign-in timed out")]
    SignInTimedOut,
    /// OAuth sign-in was denied.
    #[error("MCP sign-in was denied")]
    SignInDenied,
}

/// The result of starting an MCP OAuth sign-in.
#[derive(Clone, PartialEq, Eq, uniffi::Enum)]
pub enum McpSignInStart {
    /// The app can open the authorization URL.
    Ready {
        /// The pending sign-in id.
        sign_in_id: String,
        /// The URL to open in the browser.
        authorize_url: String,
    },
    /// The login service needs a pasted client id.
    NeedsClientId {
        /// The authorization host.
        host: String,
    },
}

impl std::fmt::Debug for McpSignInStart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Ready { .. } => "Ready",
            Self::NeedsClientId { .. } => "NeedsClientId",
        })
    }
}
