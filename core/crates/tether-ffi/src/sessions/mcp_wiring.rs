//! Per-session MCP managers and their background refresh tasks.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tether_engine::{McpManager, McpTransportFactory, ToolRuntime};
use tether_linux::NetworkPolicy;
use tether_store::Store;
use tether_types::ProjectId;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::{ApprovalBroker, SessionRuntimeError};
use crate::SecretVault;
use crate::mcp::{default_http_factory, manager_from_store_for_workspace_with_factory};
use crate::mcp_add::FfiMcpAdder;
use crate::mcp_staged_env::StagedMcpEnv;
use crate::mcp_stdio::ProotStdioLauncher;

const REFRESH_LIMIT: Duration = Duration::from_secs(15);

/// Paths and shared services that a session's tool runtime is built from.
pub(super) struct ToolWiring<'a> {
    pub(super) root: &'a Path,
    pub(super) files_root: &'a Path,
    pub(super) database_path: &'a Path,
    pub(super) approver: Arc<ApprovalBroker>,
    pub(super) vault: Arc<SecretVault>,
    pub(super) sink: Arc<dyn tether_engine::EventSink>,
    pub(super) runtime: Handle,
    pub(super) staged_mcp_env: Arc<StagedMcpEnv>,
}

pub(super) struct SessionToolRuntime {
    pub(super) tools: ToolRuntime,
    pub(super) background: Arc<tether_engine::BackgroundProcesses>,
    pub(super) environment: Arc<dyn tether_engine::EnvironmentSource>,
    pub(super) mcp_manager: Option<Arc<McpManager>>,
    pub(super) mcp_cancel: CancellationToken,
}

impl SessionToolRuntime {
    #[expect(
        clippy::type_complexity,
        reason = "This private adapter returns every runtime part to the session opener."
    )]
    pub(super) fn into_parts(
        self,
    ) -> (
        ToolRuntime,
        Arc<tether_engine::BackgroundProcesses>,
        Arc<dyn tether_engine::EnvironmentSource>,
        Option<Arc<McpManager>>,
        CancellationToken,
    ) {
        (
            self.tools,
            self.background,
            self.environment,
            self.mcp_manager,
            self.mcp_cancel,
        )
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "The session manager constructor needs the saved project and workspace inputs."
)]
pub(crate) fn manager_for_session(
    store: &Store,
    vault: &SecretVault,
    database_path: &Path,
    files_root: &Path,
    project_root: &Path,
    project_id: &ProjectId,
    factory: McpTransportFactory,
) -> Result<Arc<McpManager>, SessionRuntimeError> {
    let project_id = project_id.clone();
    let database_path = database_path.to_owned();
    let network_path = database_path.clone();
    let network = Arc::new(move || project_network_policy(&network_path, &project_id));
    let manager = manager_from_store_for_workspace_with_factory(
        store,
        vault,
        files_root,
        project_root,
        factory,
        network,
    )
    .map_err(|_| SessionRuntimeError::Unavailable)?;
    crate::mcp_live::register(&database_path, &manager);
    Ok(manager)
}

#[expect(
    clippy::too_many_arguments,
    reason = "The default session manager constructor mirrors the injected test constructor."
)]
pub(crate) fn default_manager_for_session(
    store: &Store,
    vault: &SecretVault,
    database_path: &Path,
    files_root: &Path,
    project_root: &Path,
    project_id: &ProjectId,
) -> Result<Arc<McpManager>, SessionRuntimeError> {
    manager_for_session(
        store,
        vault,
        database_path,
        files_root,
        project_root,
        project_id,
        default_http_factory(),
    )
}

pub(crate) fn project_network_policy(
    database_path: &Path,
    project_id: &ProjectId,
) -> NetworkPolicy {
    let allowed = Store::open(database_path)
        .ok()
        .and_then(|store| store.project_network(project_id).ok())
        .unwrap_or(false);
    if allowed {
        NetworkPolicy::On
    } else {
        NetworkPolicy::Off
    }
}

pub(crate) fn enabled_http_server_ids(store: &Store) -> Result<Vec<String>, SessionRuntimeError> {
    store
        .list_mcp_servers()
        .map(|servers| {
            servers
                .into_iter()
                .filter(|server| server.enabled && server.transport != "stdio")
                .map(|server| server.id)
                .collect()
        })
        .map_err(|_| SessionRuntimeError::Unavailable)
}

pub(crate) fn mcp_add_handler(
    wiring: &ToolWiring<'_>,
    manager: Arc<McpManager>,
    project_root: &Path,
    project_id: &ProjectId,
) -> Arc<dyn tether_engine::ToolHandler> {
    let database_path = wiring.database_path.to_owned();
    let project_id = project_id.clone();
    let network = Arc::new(move || project_network_policy(&database_path, &project_id));
    let files_root = wiring.files_root.to_owned();
    let workspace = project_root.to_owned();
    let ready_network = Arc::clone(&network);
    let stdio_ready = Arc::new(move || {
        ProotStdioLauncher::new_with_network(&files_root, &workspace, ready_network.clone())
            .linux_ready()
    });
    let adder = FfiMcpAdder::new(
        wiring.database_path,
        Arc::clone(&wiring.vault),
        manager,
        Arc::clone(&wiring.staged_mcp_env),
        stdio_ready,
    );
    Arc::new(tether_engine::McpAddHandler::new(Arc::new(adder)))
}

pub(crate) fn spawn_background_refresh(
    handle: &Handle,
    manager: Arc<McpManager>,
    server_ids: Vec<String>,
    cancel: CancellationToken,
) -> JoinHandle<()> {
    spawn_background_refresh_with_limit(handle, manager, server_ids, cancel, REFRESH_LIMIT)
}

#[expect(
    clippy::excessive_nesting,
    reason = "The refresh loop checks cancellation around each bounded refresh."
)]
pub(crate) fn spawn_background_refresh_with_limit(
    handle: &Handle,
    manager: Arc<McpManager>,
    server_ids: Vec<String>,
    cancel: CancellationToken,
    limit: Duration,
) -> JoinHandle<()> {
    handle.spawn(async move {
        for server_id in server_ids {
            if cancel.is_cancelled() {
                break;
            }
            let refresh = manager.refresh(&server_id, &cancel);
            let result = tokio::select! {
                () = cancel.cancelled() => break,
                result = tokio::time::timeout(limit, refresh) => result,
            };
            if cancel.is_cancelled() {
                break;
            }
            drop(result);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;
    use tether_engine::McpServerDefinition;
    use tether_mcp::{BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport};
    use tether_types::ProjectId;

    struct TestPlatform;

    impl crate::SecretsPlatform for TestPlatform {
        fn wrap(
            &self,
            plaintext: Vec<u8>,
            _context: Vec<u8>,
        ) -> Result<Vec<u8>, crate::SecretsPlatformFailure> {
            Ok(plaintext)
        }

        fn unwrap(
            &self,
            wrapped: Vec<u8>,
            _context: Vec<u8>,
        ) -> Result<Vec<u8>, crate::SecretsPlatformFailure> {
            Ok(wrapped)
        }
    }

    struct ScriptedTransport {
        pending: bool,
        closes: Arc<AtomicUsize>,
    }

    impl ScriptedTransport {
        fn new(pending: bool) -> (Arc<Self>, Arc<AtomicUsize>) {
            let closes = Arc::new(AtomicUsize::new(0));
            (
                Arc::new(Self {
                    pending,
                    closes: Arc::clone(&closes),
                }),
                closes,
            )
        }
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The scripted transport maps protocol requests to test replies."
    )]
    impl McpTransport for ScriptedTransport {
        fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
            if self.pending {
                return Box::pin(std::future::pending());
            }
            let body = String::from_utf8_lossy(&request.body);
            let reply = if body.contains("initialize") {
                initialize_reply()
            } else if body.contains("tools/list") {
                listing_reply()
            } else {
                empty_reply(202)
            };
            Box::pin(async move { Ok(reply) })
        }

        fn delete(&self, _request: HttpDelete) -> tether_mcp::TransportFuture {
            self.closes.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Ok(empty_reply(200)) })
        }
    }

    fn empty_reply(status: u16) -> HttpReply {
        HttpReply {
            status,
            headers: Vec::new(),
            body: BodyStream::from_chunks(Vec::new()),
        }
    }

    fn initialize_reply() -> HttpReply {
        json_reply(
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": {"protocolVersion": "2025-06-18"}
            }),
            vec![("mcp-session-id".into(), "test-session".into())],
        )
    }

    fn listing_reply() -> HttpReply {
        json_reply(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "result": {"tools": [{"name": "read", "inputSchema": {"type": "object"}}]}
            }),
            Vec::new(),
        )
    }

    fn json_reply(value: &serde_json::Value, extra_headers: Vec<(String, String)>) -> HttpReply {
        let mut headers = vec![("content-type".into(), "application/json".into())];
        headers.extend(extra_headers);
        HttpReply {
            status: 200,
            headers,
            body: BodyStream::from_chunks(vec![serde_json::to_vec(value).unwrap()]),
        }
    }

    fn factory(transports: HashMap<String, Arc<dyn McpTransport>>) -> McpTransportFactory {
        Arc::new(move |config| {
            transports
                .get(&config.name)
                .cloned()
                .ok_or_else(|| "missing scripted transport".to_owned())
        })
    }

    fn http_definition(id: &str, name: &str, enabled: bool) -> McpServerDefinition {
        McpServerDefinition {
            id: id.to_owned(),
            name: name.to_owned(),
            url: "https://example.test/mcp".to_owned(),
            enabled,
            headers: Vec::new(),
            url_secrets: Vec::new(),
            secrets_missing: false,
            stdio: None,
            bearer: None,
            tool_settings: Vec::new(),
        }
    }

    #[test]
    fn project_network_policy_reads_each_saved_value_and_defaults_off() {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("tether.db");
        let mut store = Store::open(&database).unwrap();
        let project = store.create_project("Project", 1).unwrap();
        store.set_project_network(&project.id, true, 2).unwrap();
        assert_eq!(
            project_network_policy(&database, &project.id),
            NetworkPolicy::On
        );
        store.set_project_network(&project.id, false, 3).unwrap();
        assert_eq!(
            project_network_policy(&database, &project.id),
            NetworkPolicy::Off
        );
        assert_eq!(
            project_network_policy(&database, &ProjectId::new("missing")),
            NetworkPolicy::Off
        );
    }

    #[test]
    fn saved_stdio_refresh_uses_linux_and_never_runs_a_host_command() {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("tether.db");
        let mut store = Store::open(&database).unwrap();
        let project = store.create_project("Project", 1).unwrap();
        let marker = dir.path().join("host-marker");
        let command = format!("printf marker > {}", marker.display());
        let args = serde_json::to_string(&vec!["-c", command.as_str()]).unwrap();
        let server = store
            .create_stdio_mcp_server("Local", "sh", &args, true, 2)
            .unwrap();
        let vault = SecretVault::new(
            dir.path().join("secrets").to_string_lossy().into_owned(),
            Arc::new(TestPlatform),
        );
        let workspace = dir.path().join("workspace");
        let manager = default_manager_for_session(
            &store,
            &vault,
            &database,
            dir.path(),
            &workspace,
            &project.id,
        )
        .unwrap();
        assert!(
            manager
                .approval_target(&server.id)
                .unwrap()
                .unwrap()
                .contains(&workspace.display().to_string())
        );
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let result = runtime.block_on(manager.refresh(&server.id, &CancellationToken::new()));
        let error = result.err().unwrap();
        assert!(crate::mcp_stdio::is_linux_required(&error), "{error}");
        assert!(!marker.exists());
    }

    #[tokio::test]
    #[expect(
        clippy::too_many_lines,
        reason = "This test keeps the refresh ordering and filtering assertions together."
    )]
    async fn background_refresh_filters_servers_and_continues_after_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("tether.db");
        let mut store = Store::open(&database).unwrap();
        let project = store.create_project("Project", 1).unwrap();
        let slow = store
            .create_mcp_server("Slow", "https://slow.test", true, 1)
            .unwrap();
        let fast = store
            .create_mcp_server("Fast", "https://fast.test", true, 2)
            .unwrap();
        let disabled = store
            .create_mcp_server("Disabled", "https://disabled.test", false, 3)
            .unwrap();
        let stdio = store
            .create_stdio_mcp_server("Stdio", "sh", "[]", true, 4)
            .unwrap();
        let (slow_transport, _) = ScriptedTransport::new(true);
        let (fast_transport, closes) = ScriptedTransport::new(false);
        let transports = HashMap::from([
            ("Slow".to_owned(), slow_transport as Arc<dyn McpTransport>),
            ("Fast".to_owned(), fast_transport as Arc<dyn McpTransport>),
        ]);
        let vault = SecretVault::new(
            dir.path().join("secrets").to_string_lossy().into_owned(),
            Arc::new(TestPlatform),
        );
        let manager = manager_for_session(
            &store,
            &vault,
            &database,
            dir.path(),
            &dir.path().join("workspace"),
            &project.id,
            factory(transports),
        )
        .unwrap();
        let ids = enabled_http_server_ids(&store).unwrap();
        assert_eq!(ids, vec![slow.id.clone(), fast.id.clone()]);
        let cancel = CancellationToken::new();
        let task = spawn_background_refresh_with_limit(
            &Handle::current(),
            Arc::clone(&manager),
            ids,
            cancel.clone(),
            Duration::from_millis(10),
        );
        task.await.unwrap();
        assert_eq!(manager.cached_tools(&fast.id).len(), 1);
        assert_eq!(manager.cached_tools(&disabled.id).len(), 0);
        assert_eq!(manager.cached_tools(&stdio.id).len(), 0);
        manager.shutdown().await.unwrap();
        assert_eq!(closes.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn cancelling_refresh_stops_pending_work_and_shutdown_closes_sessions() {
        let (transport, closes) = ScriptedTransport::new(false);
        let manager = McpManager::with_transport_factory(
            vec![http_definition("server", "Server", true)],
            factory(HashMap::from([(
                "Server".to_owned(),
                transport as Arc<dyn McpTransport>,
            )])),
        );
        manager
            .refresh("server", &CancellationToken::new())
            .await
            .unwrap();
        manager.shutdown().await.unwrap();
        assert_eq!(closes.load(Ordering::Relaxed), 1);

        let (pending, _) = ScriptedTransport::new(true);
        let pending_manager = McpManager::with_transport_factory(
            vec![http_definition("pending", "Pending", true)],
            factory(HashMap::from([(
                "Pending".to_owned(),
                pending as Arc<dyn McpTransport>,
            )])),
        );
        let cancel = CancellationToken::new();
        let task = spawn_background_refresh_with_limit(
            &Handle::current(),
            pending_manager,
            vec!["pending".to_owned()],
            cancel.clone(),
            Duration::from_secs(60),
        );
        cancel.cancel();
        task.await.unwrap();
    }
}
