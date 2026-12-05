//! Prepared tool calls and the extensible handler registry.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use tether_providers::{BoxFuture, ToolSpec};
use tether_types::{Executor, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::file_tools::FileTools;
use crate::EventSink;
use crate::permissions::Effect;

/// Context available while a handler validates a call without touching disk.
pub struct PrepareContext<'a> {
    /// The workspace boundary used to resolve file targets.
    pub guard: &'a PathGuard,
}

/// A validated call whose target and arguments are ready to execute.
#[derive(Debug, Clone)]
pub struct PreparedCall {
    /// Registered tool name.
    pub tool: String,
    /// Effect reported by the handler.
    pub effect: Effect,
    /// What the call acts on: a guarded workspace-relative path, the bare command of a `run`,
    /// or a Git target. Permission rules are made from and matched against this value, so it
    /// carries no display label.
    pub target: String,
    /// Executor selected by the handler, if any.
    pub executor: Option<Executor>,
    /// Already-parsed arguments. Execution never parses raw provider text.
    pub payload: Value,
}

impl PreparedCall {
    /// The text shown to the user: a `run` target gets its executor as a label, such as
    /// `[linux] ls -la`. Never use it for permission rules.
    #[must_use]
    pub fn display_target(&self) -> String {
        if self.effect == Effect::ProtectedEdit {
            return format!("{}\nThis changes how the agent behaves.", self.target);
        }
        if matches!(self.effect, Effect::StateWrite | Effect::StateWriteGated) {
            return state_write_display_target(self);
        }
        let background = self
            .payload
            .get("_background")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match self.executor {
            Some(Executor::Sandbox) if self.tool == "run" => format!("[sandbox] {}", self.target),
            Some(Executor::Linux) if self.tool == "run" && is_git_auth(self) => {
                git_auth_display_target(self)
            }
            Some(Executor::Linux) if self.tool == "run" => {
                format!("[linux] {}{}", self.target, background_suffix(background))
            }
            Some(Executor::Ci) if self.tool == "run" => format!("[ci] {}", self.target),
            _ => self.target.clone(),
        }
    }
}

const STATE_WRITE_PREVIEW_CHARS: usize = 120;

fn state_write_display_target(call: &PreparedCall) -> String {
    let path = state_write_path(call);
    let preview = state_write_preview(call);
    let target = preview.map_or(path.clone(), |preview| {
        format!("{path}\nPreview: {preview}")
    });
    format!(
        "{target}\nThis writes memory, vault, or skill state that persists after the session, so it needs your approval."
    )
}

fn state_write_path(call: &PreparedCall) -> String {
    match call.tool.as_str() {
        "memory" => {
            let file = if call.payload.get("target").and_then(Value::as_str) == Some("user") {
                "USER.md"
            } else {
                "MEMORY.md"
            };
            format!("memory/{file}")
        }
        "vault_write" | "vault_append" => call
            .payload
            .get("path")
            .and_then(Value::as_str)
            .map_or_else(
                || format!("vault/{}", call.target),
                |path| format!("vault/{path}"),
            ),
        "skill_manage" => {
            let name = call
                .payload
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("skill");
            let file = call
                .payload
                .get("file")
                .and_then(Value::as_str)
                .unwrap_or("SKILL.md");
            format!("skills/{name}/{file}")
        }
        _ => call.target.clone(),
    }
}

fn state_write_preview(call: &PreparedCall) -> Option<String> {
    let value = match call.tool.as_str() {
        "memory" => call
            .payload
            .get("entry")
            .or_else(|| call.payload.get("new")),
        "vault_write" | "vault_append" | "skill_manage" => call
            .payload
            .get("content")
            .or_else(|| call.payload.get("new")),
        _ => None,
    }
    .and_then(Value::as_str)?;
    Some(short_preview(value))
}

fn short_preview(value: &str) -> String {
    let value = value.replace(['\n', '\r'], " ");
    let mut preview = value
        .chars()
        .take(STATE_WRITE_PREVIEW_CHARS)
        .collect::<String>();
    if value.chars().count() > STATE_WRITE_PREVIEW_CHARS {
        preview.push('…');
    }
    preview
}

fn is_git_auth(call: &PreparedCall) -> bool {
    call.payload
        .get("_git_auth")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn git_auth_display_target(call: &PreparedCall) -> String {
    let cwd = call
        .payload
        .get("_cwd")
        .and_then(Value::as_str)
        .filter(|cwd| !cwd.is_empty())
        .unwrap_or(".");
    let remotes = call
        .payload
        .get("_git_auth_remotes")
        .and_then(Value::as_array)
        .map(|remotes| {
            remotes
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    format!("[linux] {}\nin {cwd}\nremote: {remotes}", call.target)
}

fn background_suffix(background: bool) -> &'static str {
    if background {
        " (keeps running until stopped)"
    } else {
        ""
    }
}

/// The final result returned by a tool handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    /// Compact result text sent back to the model.
    pub text: String,
}

/// Context available while a prepared call runs.
pub struct ExecuteContext<'a> {
    /// Session that owns the call.
    pub session_id: &'a SessionId,
    /// Provider call identifier.
    pub tool_call_id: &'a ToolCallId,
    /// Turn cancellation token.
    pub cancel: CancellationToken,
    /// Event sink for streamed tool output.
    pub sink: Option<&'a dyn EventSink>,
    /// Workspace boundary for the final execution check.
    pub guard: &'a PathGuard,
    /// Captures file bytes before a mutation.
    pub before_edit: &'a mut (dyn FnMut(&[PathBuf]) -> Result<(), String> + Send),
}

/// A handler owns a group of tool specifications and their prepared execution.
pub trait ToolHandler: Send + Sync {
    /// Returns the provider-facing contracts owned by this handler.
    fn specs(&self) -> Vec<ToolSpec>;
    /// Validates and prepares one call without touching disk or the network.
    ///
    /// # Errors
    /// Returns a validation error when the arguments do not match the tool.
    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String>;
    /// Executes a previously prepared call.
    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>>;

    /// Returns whether this call must be blocked in Plan mode.
    fn blocks_in_plan(&self, _call: &PreparedCall) -> bool {
        false
    }

    /// Returns whether this call supplies an in-memory approval rule.
    fn auto_approves(&self, _call: &PreparedCall) -> bool {
        false
    }
}

/// A duplicate tool name was offered by more than one handler.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegistryError {
    /// The name already belongs to another handler.
    #[error("duplicate tool: {0}")]
    DuplicateTool(String),
}

/// Routes provider calls to registered tool handlers.
pub struct ToolRegistry {
    handlers: Vec<Arc<dyn ToolHandler>>,
    owners: std::collections::HashMap<String, usize>,
}

impl ToolRegistry {
    /// Builds a registry and rejects duplicate provider-facing names.
    ///
    /// # Errors
    /// Returns [`RegistryError::DuplicateTool`] when two handlers claim one name.
    pub fn new(handlers: Vec<Arc<dyn ToolHandler>>) -> Result<Self, RegistryError> {
        let mut owners = std::collections::HashMap::new();
        for (index, handler) in handlers.iter().enumerate() {
            insert_specs(&mut owners, handler.specs(), index)?;
        }
        Ok(Self { handlers, owners })
    }

    pub(crate) fn from_single(handler: Arc<dyn ToolHandler>) -> Self {
        let mut owners = std::collections::HashMap::new();
        for spec in handler.specs() {
            owners.insert(spec.name, 0);
        }
        Self {
            handlers: vec![handler],
            owners,
        }
    }

    /// Returns every registered provider-facing specification.
    #[must_use]
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.handlers
            .iter()
            .flat_map(|handler| handler.specs())
            .collect()
    }

    /// Prepares a call, or returns an Unknown call for an unowned name.
    ///
    /// # Errors
    /// Returns handler validation errors.
    pub fn prepare(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        let Some(index) = self.owners.get(name) else {
            return Ok(PreparedCall {
                tool: name.to_owned(),
                effect: Effect::Unknown,
                target: String::new(),
                executor: None,
                payload: Value::Null,
            });
        };
        let mut call = self.handlers[*index].prepare(name, args_json, context)?;
        if call.effect == Effect::Edit
            && is_file_edit_tool(name)
            && is_protected_target(&call.target)
        {
            call.effect = Effect::ProtectedEdit;
        }
        Ok(call)
    }

    /// Executes a prepared call through its owning handler.
    ///
    /// # Errors
    /// Returns an error for an unregistered call or handler failure.
    pub fn execute<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        let Some(index) = self.owners.get(&call.tool).copied() else {
            return unknown_tool();
        };
        self.handlers[index].execute(call, context)
    }

    pub(crate) fn blocks_in_plan(&self, call: &PreparedCall) -> bool {
        self.owners
            .get(&call.tool)
            .is_some_and(|index| self.handlers[*index].blocks_in_plan(call))
    }

    pub(crate) fn auto_approves(&self, call: &PreparedCall) -> bool {
        self.owners
            .get(&call.tool)
            .is_some_and(|index| self.handlers[*index].auto_approves(call))
    }
}

fn is_file_edit_tool(name: &str) -> bool {
    matches!(
        name,
        "write_file" | "edit_file" | "multi_edit" | "delete_file" | "move_file"
    )
}

/// Project files that change how the agent behaves or which gates run. The match ignores
/// case, because a shared folder can sit on a case-insensitive file system.
fn is_protected_target(target: &str) -> bool {
    target.split(" -> ").any(|path| {
        let path = path.to_ascii_lowercase();
        matches!(
            path.as_str(),
            ".tether/config.toml" | "tether.md" | "agents.md" | "claude.md"
        ) || path.starts_with(".tether/skills/")
    })
}

fn insert_specs(
    owners: &mut std::collections::HashMap<String, usize>,
    specs: Vec<ToolSpec>,
    index: usize,
) -> Result<(), RegistryError> {
    for spec in specs {
        if owners.insert(spec.name.clone(), index).is_some() {
            return Err(RegistryError::DuplicateTool(spec.name));
        }
    }
    Ok(())
}

fn unknown_tool() -> BoxFuture<'static, Result<ToolOutput, String>> {
    Box::pin(std::future::ready(Err("unknown tool".to_owned())))
}

/// Creates the core file tool registry. Later phases pass their handlers to
/// `ToolLoop::with_handlers` through `ToolRuntime::handlers`; nothing edits this file.
pub(crate) fn default_registry(guard: PathGuard) -> ToolRegistry {
    ToolRegistry::from_single(Arc::new(FileTools::new(guard)))
}

/// The file tools plus the handlers a session was opened with.
pub(crate) fn registry_with(
    guard: PathGuard,
    extra: Vec<Arc<dyn ToolHandler>>,
) -> Result<ToolRegistry, RegistryError> {
    let mut handlers: Vec<Arc<dyn ToolHandler>> = vec![Arc::new(FileTools::new(guard))];
    handlers.extend(extra);
    ToolRegistry::new(handlers)
}

pub(crate) mod fence;
#[cfg(test)]
mod fence_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod permission_surface_tests;
#[cfg(test)]
mod tests;
