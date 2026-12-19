//! App-side MCP add and list support for project sessions.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tether_engine::{
    McpAddOutcome, McpAddRequest, McpAddTarget, McpManager, McpServerAdder, McpServerSummary,
    McpTestOutcome,
};
use tether_mcp::Secret;
use tether_secrets::SecretRef;
use tether_store::{McpServerRecord, Store};
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::mcp::{
    definition_from_store, map_manager_error, map_store_error, now_ms, status_text, validate_args,
    validate_command, validate_name, validate_url,
};
use crate::mcp_staged_env::{StagedMcpEnv, valid_env_name};

const STDIO_UNAVAILABLE: &str = "Stdio MCP servers need a project session with Linux mode installed on the full build. Ask for an HTTP server, or add this one from Settings.";
const ENV_NOT_STAGED: &str = "The values were not entered on the approval card";

pub(crate) struct FfiMcpAdder {
    database_path: PathBuf,
    vault: Arc<SecretVault>,
    manager: Arc<McpManager>,
    staged: Arc<StagedMcpEnv>,
    stdio_ready: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl FfiMcpAdder {
    pub(crate) fn new(
        database_path: &Path,
        vault: Arc<SecretVault>,
        manager: Arc<McpManager>,
        staged: Arc<StagedMcpEnv>,
        stdio_ready: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        Self {
            database_path: database_path.to_owned(),
            vault,
            manager,
            staged,
            stdio_ready,
        }
    }

    async fn add(
        &self,
        request: McpAddRequest,
        tool_call_id: &ToolCallId,
        cancel: CancellationToken,
    ) -> Result<McpAddOutcome, String> {
        validate_request(&request)?;
        if self.name_exists(&request.name)? {
            return Err("An MCP server with that name already exists".to_owned());
        }
        if matches!(&request.target, McpAddTarget::Stdio { .. }) && !self.stdio_available() {
            return Err(STDIO_UNAVAILABLE.to_owned());
        }
        let env = self.take_env(&request, tool_call_id)?;
        let (server, references) = self.create_row(&request)?;
        if let Err(error) = self.write_env(&references, &env) {
            self.rollback(&server.id, &references).await;
            return Err(error);
        }
        let definition = match self.definition(&server, &references) {
            Ok(definition) => definition,
            Err(error) => {
                self.rollback(&server.id, &references).await;
                return Err(error);
            }
        };
        if let Err(error) = self.manager.upsert(definition).await {
            self.rollback(&server.id, &references).await;
            return Err(error);
        }
        self.test_and_finish(server, references, cancel).await
    }

    fn name_exists(&self, name: &str) -> Result<bool, String> {
        let store = self.store()?;
        store
            .list_mcp_servers()
            .map(|servers| servers.into_iter().any(|server| server.name == name))
            .map_err(|error| map_store_error(error).to_string())
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The staged environment checks stay together before row creation."
    )]
    fn take_env(
        &self,
        request: &McpAddRequest,
        tool_call_id: &ToolCallId,
    ) -> Result<Vec<(String, Secret)>, String> {
        let McpAddTarget::Stdio { env_names, .. } = &request.target else {
            return Ok(Vec::new());
        };
        if env_names.is_empty() {
            return Ok(Vec::new());
        }
        let Some(mut staged) = self.staged.take(tool_call_id.as_str()) else {
            return Err(ENV_NOT_STAGED.to_owned());
        };
        if staged.len() != env_names.len()
            || env_names
                .iter()
                .any(|name| !staged.iter().any(|(staged_name, _)| staged_name == name))
        {
            return Err(ENV_NOT_STAGED.to_owned());
        }
        let mut ordered = Vec::with_capacity(staged.len());
        for name in env_names {
            let Some(index) = staged
                .iter()
                .position(|(staged_name, _)| staged_name == name)
            else {
                return Err(ENV_NOT_STAGED.to_owned());
            };
            let (_, value) = staged.remove(index);
            ordered.push((name.clone(), value));
        }
        Ok(ordered)
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The two MCP transport row shapes share one store phase."
    )]
    fn create_row(
        &self,
        request: &McpAddRequest,
    ) -> Result<(McpServerRecord, Vec<(String, String)>), String> {
        let store = self.store()?;
        match &request.target {
            McpAddTarget::Http { url } => store
                .create_mcp_server(&request.name, url, true, now_ms())
                .map(|server| (server, Vec::new()))
                .map_err(|error| map_store_error(error).to_string()),
            McpAddTarget::Stdio {
                command,
                args,
                env_names,
            } => {
                let args_json = serde_json::to_string(args)
                    .map_err(|_| "MCP stdio arguments could not be stored".to_owned())?;
                let server = store
                    .create_stdio_mcp_server(&request.name, command, &args_json, true, now_ms())
                    .map_err(|error| map_store_error(error).to_string())?;
                let references = env_names
                    .iter()
                    .enumerate()
                    .map(|(index, name)| {
                        (
                            name.clone(),
                            format!("mcp-{}-env-{index}", server.id.to_ascii_lowercase()),
                        )
                    })
                    .collect();
                Ok((server, references))
            }
        }
    }

    fn write_env(
        &self,
        references: &[(String, String)],
        values: &[(String, Secret)],
    ) -> Result<(), String> {
        for ((_, reference), (_, value)) in references.iter().zip(values) {
            let secret_ref = SecretRef::new(reference)
                .map_err(|_| "MCP secret storage is unavailable".to_owned())?;
            self.vault
                .store
                .put(&secret_ref, value)
                .map_err(|_| "MCP secret storage is unavailable".to_owned())?;
        }
        Ok(())
    }

    fn definition(
        &self,
        server: &McpServerRecord,
        references: &[(String, String)],
    ) -> Result<tether_engine::McpServerDefinition, String> {
        let mut store = self.store()?;
        if !references.is_empty() {
            store
                .replace_mcp_server_env(&server.id, references)
                .map_err(|error| map_store_error(error).to_string())?;
        }
        definition_from_store(&store, &self.vault, server).map_err(|error| error.to_string())
    }

    async fn test_and_finish(
        &self,
        server: McpServerRecord,
        references: Vec<(String, String)>,
        cancel: CancellationToken,
    ) -> Result<McpAddOutcome, String> {
        let result = self.manager.test(&server.id, &cancel).await;
        match result {
            Ok(listing) => Ok(McpAddOutcome {
                server_id: server.id,
                name: server.name,
                tool_names: listing.tools.into_iter().map(|tool| tool.name).collect(),
                test: McpTestOutcome::Passed,
            }),
            Err(error) => {
                let safe = map_manager_error(&error).to_string();
                let store = self.store()?;
                store
                    .set_mcp_server_enabled(&server.id, false)
                    .map_err(|error| map_store_error(error).to_string())?;
                self.manager
                    .set_enabled(&server.id, false)
                    .await
                    .map_err(|_| "MCP server could not be disabled".to_owned())?;
                drop(references);
                Ok(McpAddOutcome {
                    server_id: server.id,
                    name: server.name,
                    tool_names: Vec::new(),
                    test: McpTestOutcome::Failed(safe),
                })
            }
        }
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Rollback drops each validated secret reference before the row and manager."
    )]
    async fn rollback(&self, id: &str, references: &[(String, String)]) {
        for (_, reference) in references {
            if let Ok(secret_ref) = SecretRef::new(reference) {
                drop(self.vault.store.delete(&secret_ref));
            }
        }
        if let Ok(store) = self.store() {
            drop(store.delete_mcp_server(id));
        }
        drop(self.manager.remove(id).await);
    }

    fn store(&self) -> Result<Store, String> {
        Store::open(&self.database_path).map_err(|_| "MCP server storage is unavailable".to_owned())
    }
}

impl McpServerAdder for FfiMcpAdder {
    fn stdio_available(&self) -> bool {
        (self.stdio_ready)()
    }

    fn list_servers(&self) -> Vec<McpServerSummary> {
        let Ok(store) = self.store() else {
            return Vec::new();
        };
        store
            .list_mcp_servers()
            .unwrap_or_default()
            .into_iter()
            .map(|server| McpServerSummary {
                name: server.name,
                transport: server.transport,
                enabled: server.enabled,
                status: self
                    .manager
                    .status(&server.id)
                    .as_ref()
                    .map_or_else(|| "not_tried".to_owned(), status_text),
                tool_count: self.manager.cached_tools(&server.id).len(),
            })
            .collect()
    }

    fn add_server<'a>(
        &'a self,
        request: McpAddRequest,
        tool_call_id: &'a ToolCallId,
        cancel: CancellationToken,
    ) -> tether_engine::BoxFuture<'a, Result<McpAddOutcome, String>> {
        Box::pin(async move {
            let result = self.add(request, tool_call_id, cancel).await;
            // Whatever the outcome, the typed values do not stay in memory for this call.
            self.staged.clear(tool_call_id.as_str());
            result
        })
    }
}

fn validate_request(request: &McpAddRequest) -> Result<(), String> {
    validate_name(&request.name).map_err(|error| error.to_string())?;
    match &request.target {
        McpAddTarget::Http { url } => validate_url(url).map_err(|error| error.to_string()),
        McpAddTarget::Stdio {
            command,
            args,
            env_names,
        } => {
            validate_command(command).map_err(|error| error.to_string())?;
            validate_args(args).map_err(|error| error.to_string())?;
            validate_env_names(env_names)
        }
    }
}

fn validate_env_names(names: &[String]) -> Result<(), String> {
    if names.len() > 16 {
        return Err("MCP servers support at most 16 environment entries".to_owned());
    }
    let mut seen = HashSet::new();
    for name in names {
        if !valid_env_name(name) {
            return Err("invalid MCP environment name".to_owned());
        }
        if !seen.insert(name) {
            return Err("MCP environment names must not repeat".to_owned());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "mcp_add_tests.rs"]
mod tests;
