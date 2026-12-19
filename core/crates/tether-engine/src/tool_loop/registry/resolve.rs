use std::collections::HashMap;

use tether_providers::BoxFuture;

use super::super::stream::Call;
use super::{ToolOutput, ToolRegistry};

pub(super) fn tool_name<'a>(owners: &HashMap<String, usize>, name: &'a str) -> Option<&'a str> {
    if owners.contains_key(name) {
        return Some(name);
    }
    let mut parts = name.split(':');
    let prefix = parts.next()?;
    let tool = parts.next()?;
    let valid_prefix = !prefix.is_empty()
        && prefix
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if parts.next().is_some() || !valid_prefix || !owners.contains_key(tool) {
        None
    } else {
        Some(tool)
    }
}

impl ToolRegistry {
    pub(super) fn owner_of(&self, tool: &str) -> Option<usize> {
        self.owners.get(tool).copied().or_else(|| {
            self.handlers
                .iter()
                .position(|handler| handler.serves(tool))
        })
    }
}

pub(super) fn unknown_tool() -> BoxFuture<'static, Result<ToolOutput, String>> {
    Box::pin(std::future::ready(Err("unknown tool".to_owned())))
}

pub(super) fn is_file_edit_tool(name: &str) -> bool {
    matches!(
        name,
        "write_file" | "edit_file" | "multi_edit" | "delete_file" | "move_file"
    )
}

/// Project files that change how the agent behaves or which gates run. The match ignores
/// case, because a shared folder can sit on a case-insensitive file system.
pub(super) fn is_protected_target(target: &str) -> bool {
    target.split(" -> ").any(|path| {
        let path = path.to_ascii_lowercase();
        matches!(
            path.as_str(),
            ".tether/config.toml" | "tether.md" | "agents.md" | "claude.md"
        ) || path.starts_with(".tether/skills/")
            || path.starts_with(".agents/skills/")
    })
}

impl ToolRegistry {
    /// Rewrites each call name to the owned tool name, so the saved reply, the events, and the
    /// permission checks all see the plain name.
    pub(in crate::tool_loop) fn canonicalize(&self, calls: &mut [Call]) {
        for call in calls {
            call.name = self.canonical_name(&call.name);
        }
    }
}
