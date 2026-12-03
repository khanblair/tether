//! Public value types returned by an MCP session.

/// A tool advertised by an MCP server.
#[derive(Clone, Debug, PartialEq)]
pub struct McpTool {
    /// Tool name as advertised by the server.
    pub name: String,
    /// Optional display title.
    pub title: Option<String>,
    /// Optional description.
    pub description: Option<String>,
    /// Compact JSON input schema.
    pub input_schema_json: String,
    /// MCP read-only hint.
    pub read_only_hint: Option<bool>,
    /// MCP destructive hint.
    pub destructive_hint: Option<bool>,
}

/// Tools and non-fatal warnings from a list operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpToolList {
    /// Valid tools.
    pub tools: Vec<McpTool>,
    /// Warnings for skipped malformed tools.
    pub warnings: Vec<String>,
}

/// Rendered result of an MCP tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpToolResult {
    /// Text returned by the tool.
    pub text: String,
    /// Whether the server reported an error.
    pub is_error: bool,
    /// Whether the result was bounded.
    pub truncated: bool,
}
