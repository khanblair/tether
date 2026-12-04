//! MCP client for Streamable HTTP servers.

mod names;
mod protocol;
mod render;
mod session;
mod session_support;
mod stdio;
mod stdio_session;
mod tool_parsing;
mod transport;

pub use names::{namespaced_tool_name, parse_namespaced_tool_name};
pub use session::{McpConnection, McpSession, McpTool, McpToolList, McpToolResult};
pub use stdio::{
    McpServer, StdioChild, StdioFuture, StdioLaunchFuture, StdioLaunchSpec, StdioLauncher,
    StdioServerConfig, TokioStdioLauncher,
};
pub use tether_secrets::Secret;
pub use transport::{
    BodyStream, HttpDelete, HttpPost, HttpReply, McpError, McpServerConfig, McpTransport,
    ReqwestMcpTransport, TransportFuture,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hardening_tests;

#[cfg(test)]
mod stdio_tests;
