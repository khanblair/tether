//! App-side MCP add and list support for project sessions.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tether_engine::{
    McpAddOutcome, McpAddRequest, McpManager, McpServerAdder, McpServerSummary, McpTestOutcome,
    McpUpdateRequest,
};
use tether_store::{McpServerRecord, Store};
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::mcp::{map_manager_error, map_store_error, status_text};
use crate::mcp_staged_env::StagedMcpEnv;

pub(crate) struct FfiMcpAdder {
    pub(crate) database_path: PathBuf,
    pub(crate) vault: Arc<SecretVault>,
    pub(crate) manager: Arc<McpManager>,
    pub(crate) staged: Arc<StagedMcpEnv>,
    pub(crate) stdio_ready: Arc<dyn Fn() -> bool + Send + Sync>,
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

    pub(crate) async fn test_and_finish(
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
            Err(error) if error.contains(tether_mcp::MCP_SIGN_IN_REQUIRED) => Ok(McpAddOutcome {
                server_id: server.id,
                name: server.name,
                tool_names: Vec::new(),
                test: McpTestOutcome::NeedsSignIn,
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
                crate::mcp_live::sync_server(
                    &self.database_path,
                    &self.vault,
                    &server.id,
                    Some(&self.manager),
                );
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

    pub(crate) fn store(&self) -> Result<Store, String> {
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
            let result = crate::mcp_add_secrets::add(self, request, tool_call_id, cancel).await;
            // Whatever the outcome, the typed values do not stay in memory for this call.
            self.staged.clear(tool_call_id.as_str());
            result
        })
    }

    fn update_server<'a>(
        &'a self,
        request: McpUpdateRequest,
        tool_call_id: &'a ToolCallId,
        cancel: CancellationToken,
    ) -> tether_engine::BoxFuture<'a, Result<McpAddOutcome, String>> {
        Box::pin(async move {
            let result = crate::mcp_add_update::update(self, request, tool_call_id, cancel).await;
            self.staged.clear(tool_call_id.as_str());
            result
        })
    }

    fn saved_address(&self, name: &str) -> Option<String> {
        crate::mcp_add_update::saved_address(self, name)
    }
}

#[cfg(test)]
#[path = "mcp_add_tests.rs"]
mod tests;
