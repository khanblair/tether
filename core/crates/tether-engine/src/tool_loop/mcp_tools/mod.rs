//! MCP and web network tools.

mod add;
mod add_validate;
mod google;
mod google_args;
mod google_output;
mod manager;
mod mcp;
mod update;
mod web;

#[cfg(test)]
#[path = "add_tests.rs"]
mod add_tests;
#[cfg(test)]
mod google_tests;

pub use add::{
    McpAddHandler, McpAddOutcome, McpAddRequest, McpAddTarget, McpHeaderSpec, McpServerAdder,
    McpServerSummary, McpTestOutcome,
};
pub use google::GoogleTools;
pub use manager::{
    McpApproval, McpManager, McpServerDefinition, McpServerSnapshot, McpServerStatus,
    McpToolSetting, McpTransportFactory,
};
pub use mcp::McpToolsHandler;
pub use update::McpUpdateRequest;
pub use web::WebTools;
