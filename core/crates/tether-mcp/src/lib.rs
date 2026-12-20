//! MCP client for Streamable HTTP servers.

mod era_cache;
mod error;
mod modern;
mod modern_stdio;
mod names;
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

pub use names::{namespaced_tool_name, parse_namespaced_tool_name};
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
