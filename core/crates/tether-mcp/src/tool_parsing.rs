use serde_json::Value;

use crate::McpToolList;
use crate::session::McpTool;

pub(crate) fn list_params(cursor: Option<&String>) -> Value {
    cursor.map_or_else(
        || serde_json::json!({}),
        |value| serde_json::json!({"cursor": value}),
    )
}

pub(crate) fn add_tools(listing: &mut McpToolList, page: &[Value]) {
    for raw in page {
        if listing.tools.len() == 500 {
            return;
        }
        match parse_tool(raw) {
            Some(tool) => listing.tools.push(tool),
            None => listing
                .warnings
                .push("skipped malformed MCP tool".to_owned()),
        }
    }
}

fn parse_tool(raw: &Value) -> Option<McpTool> {
    let object = raw.as_object()?;
    let name = object.get("name")?.as_str()?.to_owned();
    let schema = object.get("inputSchema")?.as_object()?;
    if name.is_empty() {
        return None;
    }
    let annotations = object.get("annotations").and_then(Value::as_object);
    Some(McpTool {
        name,
        title: object
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_owned),
        description: object
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned),
        input_schema_json: serde_json::to_string(schema).ok()?,
        read_only_hint: annotations
            .and_then(|value| value.get("readOnlyHint"))
            .and_then(Value::as_bool),
        destructive_hint: annotations
            .and_then(|value| value.get("destructiveHint"))
            .and_then(Value::as_bool),
    })
}
