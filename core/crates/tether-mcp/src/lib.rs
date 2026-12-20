//! MCP client for Streamable HTTP servers.

mod era_cache;
mod error;
mod modern;
mod modern_stdio;
mod names;
mod oauth;
mod protocol;
mod render;
mod session;
mod session_legacy;
mod session_support;
mod sse_session;
mod sse_transport;
mod stdio;
mod stdio_session;
mod tool_parsing;
mod transport;
mod url;
mod versions;

pub use error::MCP_SIGN_IN_REQUIRED;

/// Returns a random 128-bit lowercase hexadecimal identifier.
#[must_use]
pub fn random_hex_id() -> Option<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    let mut id = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        std::fmt::Write::write_fmt(&mut id, format_args!("{byte:02x}")).ok()?;
    }
    Some(id)
}
pub use names::{namespaced_tool_name, parse_namespaced_tool_name};
pub use oauth::{
    BearerChallenge, BearerFuture, BearerProvider, Begin, CredentialError, CredentialStore,
    OAuthCredential, OAuthError, OAuthFlow, OAuthFuture, OAuthHttp, OAuthHttpError, OAuthMethod,
    OAuthRequest, OAuthResponse, OAuthTransport, PastedClient, PendingSignIn, ReqwestOAuthHttp,
    SignInRequest, StoredBearer, origin_for_url,
};
pub use session::{McpConnection, McpSession, McpTool, McpToolList, McpToolResult};
pub use stdio::{
    McpServer, StdioChild, StdioFuture, StdioLaunchFuture, StdioLaunchSpec, StdioLauncher,
    StdioServerConfig, TokioStdioLauncher,
};
pub use tether_secrets::Secret;
pub use transport::{
    BodyStream, HttpDelete, HttpGet, HttpPost, HttpReply, McpError, McpServerConfig, McpTransport,
    ReqwestMcpTransport, TransportFuture,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hardening_tests;

#[cfg(test)]
#[path = "url_tests.rs"]
mod url_tests;

#[cfg(test)]
mod stdio_tests;

#[cfg(test)]
mod modern_stdio_tests;

#[cfg(test)]
mod modern_tests;

#[cfg(test)]
mod sse_transport_tests;
