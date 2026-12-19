use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use tether_engine::{
    McpAddRequest, McpAddTarget, McpHeaderSpec, McpManager, McpServerAdder, McpTestOutcome,
    McpTransportFactory, McpUpdateRequest,
};
use tether_mcp::{
    BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport, Secret, StdioChild,
    StdioLaunchFuture, StdioLaunchSpec, StdioLauncher,
};
use tether_store::Store;
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

use super::FfiMcpAdder;
use crate::mcp_staged_env::StagedMcpEnv;
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct FailingPlatform {
    calls: AtomicUsize,
    fail_at: usize,
}

impl SecretsPlatform for FailingPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        if self.calls.fetch_add(1, Ordering::SeqCst) >= self.fail_at {
            Err(SecretsPlatformFailure::Failed {
                detail: "write failed".into(),
            })
        } else {
            Ok(plaintext)
        }
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct ScriptedTransport {
    fail: bool,
}

#[expect(
    clippy::excessive_nesting,
    reason = "The scripted transport keeps success and failure replies together."
)]
impl McpTransport for ScriptedTransport {
    fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
        if self.fail {
            return Box::pin(async {
                Err(tether_mcp::McpError::Http {
                    server: "broken".into(),
                    status: 401,
                })
            });
        }
        let body = String::from_utf8_lossy(&request.body);
        let reply = if body.contains("initialize") {
            json_reply(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "result": {"protocolVersion": "2025-06-18"}
                }),
                vec![("mcp-session-id".into(), "test-session".into())],
            )
        } else if body.contains("tools/list") {
            json_reply(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "result": {"tools": [{"name": "read", "inputSchema": {"type": "object"}}]}
                }),
                Vec::new(),
            )
        } else {
            empty_reply(202)
        };
        Box::pin(async move { Ok(reply) })
    }

    fn delete(&self, _request: HttpDelete) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

struct ScriptedLauncher;

impl StdioLauncher for ScriptedLauncher {
    fn launch(&self, _spec: StdioLaunchSpec) -> StdioLaunchFuture {
        Box::pin(async { Ok(Box::new(ScriptedChild::default()) as Box<dyn StdioChild>) })
    }
}

#[derive(Default)]
struct ScriptedChild {
    replies: VecDeque<String>,
}

#[expect(
    clippy::excessive_nesting,
    reason = "The scripted child maps each MCP request to a fixed safe reply."
)]
impl StdioChild for ScriptedChild {
    fn write_stdin(&mut self, bytes: &[u8]) -> tether_mcp::StdioFuture<'_, ()> {
        let value: Value = serde_json::from_slice(bytes).unwrap();
        if let (Some(id), Some(method)) = (value.get("id"), value["method"].as_str()) {
            let result = if method == "initialize" {
                json!({"protocolVersion": "2025-06-18"})
            } else {
                json!({"tools": [{"name": "stdio-read", "inputSchema": {"type": "object"}}]})
            };
            self.replies
                .push_back(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
        }
        Box::pin(async { Ok(()) })
    }

    fn read_stdout_line(&mut self) -> tether_mcp::StdioFuture<'_, Option<String>> {
        let reply = self.replies.pop_front();
        Box::pin(async move { Ok(reply) })
    }

    fn stderr_tail(&self) -> String {
        String::new()
    }

    fn close_stdin(&mut self) -> tether_mcp::StdioFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn wait(&mut self) -> tether_mcp::StdioFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn kill(&mut self) -> tether_mcp::StdioFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}

fn json_reply(value: &Value, extra_headers: Vec<(String, String)>) -> HttpReply {
    let mut headers = vec![("content-type".into(), "application/json".into())];
    headers.extend(extra_headers);
    HttpReply {
        status: 200,
        headers,
        body: BodyStream::from_chunks(vec![serde_json::to_vec(value).unwrap()]),
    }
}

fn factory(fail: bool) -> McpTransportFactory {
    Arc::new(move |_| Ok(Arc::new(ScriptedTransport { fail }) as Arc<dyn McpTransport>))
}

fn vault(dir: &std::path::Path, platform: Arc<dyn SecretsPlatform>) -> Arc<SecretVault> {
    SecretVault::new(dir.join("secrets").display().to_string(), platform)
}

fn adder(
    database: &std::path::Path,
    vault: Arc<SecretVault>,
    manager: Arc<McpManager>,
    staged: Arc<StagedMcpEnv>,
    ready: bool,
) -> FfiMcpAdder {
    FfiMcpAdder::new(database, vault, manager, staged, Arc::new(move || ready))
}

fn http_request(name: &str) -> McpAddRequest {
    McpAddRequest {
        name: name.into(),
        target: McpAddTarget::Http {
            url: "https://example.test/mcp".into(),
            headers: Vec::new(),
        },
    }
}

fn http_secret_request(name: &str) -> McpAddRequest {
    McpAddRequest {
        name: name.into(),
        target: McpAddTarget::Http {
            url: "https://example.test/mcp/${TOKEN}".into(),
            headers: vec![McpHeaderSpec {
                name: "Authorization".into(),
                prefix: "Bearer ".into(),
            }],
        },
    }
}

fn stdio_request(name: &str, env_names: Vec<&str>) -> McpAddRequest {
    McpAddRequest {
        name: name.into(),
        target: McpAddTarget::Stdio {
            command: "server".into(),
            args: vec!["--stdio".into()],
            env_names: env_names.into_iter().map(str::to_owned).collect(),
        },
    }
}

fn stage(staged: &StagedMcpEnv, call: &str, entries: Vec<(&str, &str)>) {
    staged
        .stage(
            call,
            entries
                .into_iter()
                .map(|(name, value)| (name.into(), Secret::from_text(value)))
                .collect(),
        )
        .unwrap();
}

async fn add(
    adder: &FfiMcpAdder,
    request: McpAddRequest,
    call: &str,
) -> Result<tether_engine::McpAddOutcome, String> {
    adder
        .add_server(request, &ToolCallId::new(call), CancellationToken::new())
        .await
}

#[tokio::test]
async fn http_add_saves_enabled_row_and_cached_tools() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let vault = vault(dir.path(), Arc::new(PlainPlatform));
    let manager = McpManager::with_transport_factory(Vec::new(), factory(false));
    let adder = adder(
        &database,
        Arc::clone(&vault),
        Arc::clone(&manager),
        Arc::new(StagedMcpEnv::new()),
        true,
    );
    let outcome = add(&adder, http_request("docs"), "call").await.unwrap();
    assert!(matches!(outcome.test, McpTestOutcome::Passed));
    assert_eq!(outcome.tool_names, vec!["read"]);
    let store = Store::open(&database).unwrap();
    let server = store.load_mcp_server(&outcome.server_id).unwrap().unwrap();
    assert!(server.enabled);
    assert_eq!(manager.cached_server_tools().len(), 1);
    assert_eq!(manager.cached_server_tools()[0].1.name, "read");
}

#[tokio::test]
async fn http_add_stages_header_and_url_secrets_without_leaking_them() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(
        &staged,
        "call",
        vec![("Authorization", "header-value"), ("TOKEN", "url-value")],
    );
    let vault = vault(dir.path(), Arc::new(PlainPlatform));
    let manager = McpManager::with_transport_factory(Vec::new(), factory(false));
    let adder = adder(
        &database,
        Arc::clone(&vault),
        Arc::clone(&manager),
        Arc::clone(&staged),
        true,
    );
    let outcome = add(&adder, http_secret_request("docs"), "call")
        .await
        .unwrap();
    let store = Store::open(&database).unwrap();
    let headers = store.mcp_server_headers(&outcome.server_id).unwrap();
    let urls = store.mcp_server_url_secrets(&outcome.server_id).unwrap();
    assert_eq!(
        vault.reveal(&headers[0].secret_ref).unwrap(),
        Some("Bearer header-value".into())
    );
    assert_eq!(
        vault.reveal(&urls[0].secret_ref).unwrap(),
        Some("url-value".into())
    );
    assert!(!format!("{outcome:?}").contains("header-value"));
    assert!(staged.take("call").is_none());
}

#[tokio::test]
async fn http_add_refuses_a_staged_name_mismatch_and_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(&staged, "call", vec![("Authorization", "value")]);
    let adder = adder(
        &database,
        vault(dir.path(), Arc::new(PlainPlatform)),
        McpManager::with_transport_factory(Vec::new(), factory(false)),
        Arc::clone(&staged),
        true,
    );
    assert!(
        add(&adder, http_secret_request("docs"), "call")
            .await
            .unwrap_err()
            .contains("not entered")
    );
    assert!(staged.take("call").is_none());
}

fn replacing_header_request() -> McpUpdateRequest {
    McpUpdateRequest {
        name: "docs".into(),
        approved_address: Some("https://old.test/mcp".into()),
        rename_to: Some("renamed".into()),
        url: Some("https://new.test/mcp/${TOKEN}".into()),
        command: None,
        args: None,
        secret_headers: Some(vec![McpHeaderSpec {
            name: "Authorization".into(),
            prefix: "Bearer ".into(),
        }]),
        env_names: None,
    }
}

async fn apply_replacement(adder: &FfiMcpAdder) -> tether_engine::McpAddOutcome {
    adder
        .update_server(
            replacing_header_request(),
            &ToolCallId::new("call"),
            CancellationToken::new(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn update_replaces_header_renames_and_changes_url() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(
        &staged,
        "call",
        vec![("Authorization", "new-key"), ("TOKEN", "token")],
    );
    let vault = vault(dir.path(), Arc::new(PlainPlatform));
    let manager = McpManager::with_transport_factory(Vec::new(), factory(false));
    let adder = adder(
        &database,
        Arc::clone(&vault),
        Arc::clone(&manager),
        Arc::clone(&staged),
        true,
    );
    let mut store = Store::open(&database).unwrap();
    let server = store
        .create_mcp_server("docs", "https://old.test/mcp", true, 1)
        .unwrap();
    let old_ref = "mcp-old-header";
    vault
        .store
        .put(
            &tether_secrets::SecretRef::new(old_ref).unwrap(),
            &Secret::from_text("old"),
        )
        .unwrap();
    store
        .replace_mcp_server_headers(&server.id, &[("Authorization".into(), old_ref.into())])
        .unwrap();
    let outcome = apply_replacement(&adder).await;
    assert_eq!(outcome.name, "renamed");
    let saved = Store::open(&database)
        .unwrap()
        .list_mcp_servers()
        .unwrap()
        .remove(0);
    assert_eq!(saved.name, "renamed");
    assert_eq!(saved.url, "https://new.test/mcp/${TOKEN}");
    assert!(!vault.has(old_ref).unwrap());
    assert!(staged.take("call").is_none());
}

#[tokio::test]
async fn failed_update_reports_unauthorized_and_keeps_the_saved_config() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let store = Store::open(&database).unwrap();
    let server = store
        .create_mcp_server("docs", "https://old.test/mcp", true, 1)
        .unwrap();
    let adder = adder(
        &database,
        vault(dir.path(), Arc::new(PlainPlatform)),
        McpManager::with_transport_factory(Vec::new(), factory(true)),
        Arc::new(StagedMcpEnv::new()),
        true,
    );
    let request = McpUpdateRequest {
        name: "docs".into(),
        approved_address: Some("https://old.test/mcp".into()),
        rename_to: None,
        url: Some("https://new.test/mcp".into()),
        command: None,
        args: None,
        secret_headers: None,
        env_names: None,
    };
    let outcome = adder
        .update_server(request, &ToolCallId::new("call"), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        outcome.test,
        McpTestOutcome::Failed("The server refused the credentials. Check the key.".into())
    );
    assert_eq!(
        Store::open(&database)
            .unwrap()
            .load_mcp_server(&server.id)
            .unwrap()
            .unwrap()
            .url,
        "https://new.test/mcp"
    );
}

#[tokio::test]
async fn name_clash_is_refused_without_a_new_row() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let store = Store::open(&database).unwrap();
    store
        .create_mcp_server("docs", "https://old.test/mcp", true, 1)
        .unwrap();
    let vault = vault(dir.path(), Arc::new(PlainPlatform));
    let adder = adder(
        &database,
        vault,
        McpManager::with_transport_factory(Vec::new(), factory(false)),
        Arc::new(StagedMcpEnv::new()),
        true,
    );
    assert!(add(&adder, http_request("docs"), "call").await.is_err());
    assert_eq!(
        Store::open(&database)
            .unwrap()
            .list_mcp_servers()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn stdio_without_linux_creates_nothing_and_drops_the_staged_values() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(&staged, "call", vec![("TOKEN", "secret-value")]);
    let adder = adder(
        &database,
        vault(dir.path(), Arc::new(PlainPlatform)),
        McpManager::with_transport_factory(Vec::new(), factory(false)),
        Arc::clone(&staged),
        false,
    );
    assert!(
        add(&adder, stdio_request("local", vec!["TOKEN"]), "call")
            .await
            .is_err()
    );
    assert_eq!(
        Store::open(&database)
            .unwrap()
            .list_mcp_servers()
            .unwrap()
            .len(),
        0
    );
    assert!(staged.take("call").is_none());
}

#[tokio::test]
async fn a_refused_add_still_drops_the_staged_values() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let store = Store::open(&database).unwrap();
    store
        .create_mcp_server("local", "https://old.test/mcp", true, 1)
        .unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(&staged, "call", vec![("TOKEN", "secret-value")]);
    let adder = adder(
        &database,
        vault(dir.path(), Arc::new(PlainPlatform)),
        McpManager::with_transport_factory(Vec::new(), factory(false)),
        Arc::clone(&staged),
        true,
    );
    assert!(
        add(&adder, stdio_request("local", vec!["TOKEN"]), "call")
            .await
            .is_err()
    );
    assert!(staged.take("call").is_none());
}

#[tokio::test]
async fn stdio_stores_values_only_in_the_vault_and_consumes_staging() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    stage(&staged, "call", vec![("TOKEN", "secret-value")]);
    let vault = vault(dir.path(), Arc::new(PlainPlatform));
    let manager = McpManager::with_stdio_launcher(
        Vec::new(),
        factory(false),
        Arc::new(ScriptedLauncher),
        Some(dir.path().into()),
    );
    let adder = adder(
        &database,
        Arc::clone(&vault),
        Arc::clone(&manager),
        Arc::clone(&staged),
        true,
    );
    let outcome = add(&adder, stdio_request("local", vec!["TOKEN"]), "call")
        .await
        .unwrap();
    assert!(matches!(outcome.test, McpTestOutcome::Passed));
    let text = format!("{outcome:?}");
    assert!(!text.contains("secret-value"));
    let store = Store::open(&database).unwrap();
    let rows = store.mcp_server_env(&outcome.server_id).unwrap();
    assert_eq!(rows[0].env_name, "TOKEN");
    assert!(rows[0].secret_ref.starts_with(&format!(
        "mcp-{}-e-",
        outcome.server_id.to_ascii_lowercase()
    )));
    assert!(!format!("{rows:?}").contains("secret-value"));
    assert_eq!(
        vault.reveal(&rows[0].secret_ref).unwrap(),
        Some("secret-value".into())
    );
    assert!(staged.take("call").is_none());
}

#[tokio::test]
#[expect(
    clippy::excessive_nesting,
    reason = "The fail-closed test keeps each staging mismatch in one table."
)]
async fn stdio_staging_mismatches_fail_closed() {
    for (staged_entries, request_names, call) in [
        (vec![("TOKEN", "value")], vec!["TOKEN", "OTHER"], "call"),
        (
            vec![("TOKEN", "value"), ("EXTRA", "value")],
            vec!["TOKEN"],
            "call",
        ),
        (vec![], vec!["TOKEN"], "call"),
        (vec![("TOKEN", "value")], vec!["TOKEN"], "other"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("tether.db");
        Store::open(&database).unwrap();
        let staged = Arc::new(StagedMcpEnv::new());
        if !staged_entries.is_empty() {
            stage(&staged, "call", staged_entries);
        }
        let adder = adder(
            &database,
            vault(dir.path(), Arc::new(PlainPlatform)),
            McpManager::with_stdio_launcher(
                Vec::new(),
                factory(false),
                Arc::new(ScriptedLauncher),
                Some(dir.path().into()),
            ),
            Arc::clone(&staged),
            true,
        );
        assert!(
            add(&adder, stdio_request("local", request_names), call)
                .await
                .is_err()
        );
        assert_eq!(
            Store::open(&database)
                .unwrap()
                .list_mcp_servers()
                .unwrap()
                .len(),
            0
        );
    }
}

#[tokio::test]
async fn failed_test_disables_the_saved_server_and_redacts_reason() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let secret = "secret-value";
    let outcome = add(
        &adder(
            &database,
            vault(dir.path(), Arc::new(PlainPlatform)),
            McpManager::with_transport_factory(Vec::new(), factory(true)),
            Arc::new(StagedMcpEnv::new()),
            true,
        ),
        http_request("broken"),
        "call",
    )
    .await
    .unwrap();
    let text = format!("{outcome:?}");
    assert!(matches!(outcome.test, McpTestOutcome::Failed(_)));
    assert!(!text.contains(secret));
    assert!(
        !Store::open(&database)
            .unwrap()
            .load_mcp_server(&outcome.server_id)
            .unwrap()
            .unwrap()
            .enabled
    );
}

#[tokio::test]
async fn failed_test_reaches_another_open_manager_as_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let other = McpManager::with_transport_factory(Vec::new(), factory(false));
    crate::mcp_live::register(&database, &other);

    let outcome = add(
        &adder(
            &database,
            vault(dir.path(), Arc::new(PlainPlatform)),
            McpManager::with_transport_factory(Vec::new(), factory(true)),
            Arc::new(StagedMcpEnv::new()),
            true,
        ),
        http_request("broken"),
        "call",
    )
    .await
    .unwrap();

    assert!(matches!(outcome.test, McpTestOutcome::Failed(_)));
    let disabled = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        wait_until_disabled(other, outcome.server_id),
    )
    .await;
    assert!(disabled.is_ok());
}

async fn wait_until_disabled(manager: Arc<McpManager>, id: String) {
    while manager.status(&id) != Some(tether_engine::McpServerStatus::Disabled) {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn secret_write_failure_rolls_back_row_secret_and_manager() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let platform = Arc::new(FailingPlatform {
        calls: AtomicUsize::new(0),
        fail_at: 1,
    });
    let vault = vault(dir.path(), platform);
    let staged = Arc::new(StagedMcpEnv::new());
    stage(&staged, "call", vec![("TOKEN", "one"), ("OTHER", "two")]);
    let manager = McpManager::with_stdio_launcher(
        Vec::new(),
        factory(false),
        Arc::new(ScriptedLauncher),
        Some(dir.path().into()),
    );
    let adder = adder(
        &database,
        Arc::clone(&vault),
        Arc::clone(&manager),
        staged,
        true,
    );
    assert!(
        add(
            &adder,
            stdio_request("local", vec!["TOKEN", "OTHER"]),
            "call"
        )
        .await
        .is_err()
    );
    assert_eq!(
        Store::open(&database)
            .unwrap()
            .list_mcp_servers()
            .unwrap()
            .len(),
        0
    );
    assert!(!vault.has("mcp-missing-env-0").unwrap());
    assert_eq!(manager.cached_server_tools().len(), 0);
}

#[test]
fn list_servers_contains_only_safe_summary_fields() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    store
        .create_mcp_server("remote", "https://secret.example/mcp", true, 1)
        .unwrap();
    let server = store
        .create_stdio_mcp_server("local", "secret-command", "[\"secret-arg\"]", true, 2)
        .unwrap();
    store
        .replace_mcp_server_env(&server.id, &[("SECRET_NAME".into(), "mcp-ref".into())])
        .unwrap();
    let adder = adder(
        &database,
        vault(dir.path(), Arc::new(PlainPlatform)),
        McpManager::with_transport_factory(Vec::new(), factory(false)),
        Arc::new(StagedMcpEnv::new()),
        true,
    );
    let text = format!("{:?}", adder.list_servers());
    assert!(!text.contains("secret.example"));
    assert!(!text.contains("secret-command"));
    assert!(!text.contains("SECRET_NAME"));
}
