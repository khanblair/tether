use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use tether_engine::{
    McpAddHandler, McpHeaderSpec, McpManager, McpServerAdder, McpTestOutcome, McpTransportFactory,
    McpUpdateRequest, PrepareContext, ToolHandler,
};
use tether_mcp::{BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport, Secret};
use tether_store::{McpServerRecord, McpServerUpdate, Store};
use tether_types::ToolCallId;
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use crate::mcp_add::FfiMcpAdder;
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

struct HealthyTransport {
    calls: Arc<AtomicUsize>,
}

impl McpTransport for HealthyTransport {
    fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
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
                    "result": {"tools": []}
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

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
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

fn factory(calls: Arc<AtomicUsize>) -> McpTransportFactory {
    Arc::new(move |_| {
        Ok(Arc::new(HealthyTransport {
            calls: Arc::clone(&calls),
        }) as Arc<dyn McpTransport>)
    })
}

fn setup(
    dir: &tempfile::TempDir,
    calls: Arc<AtomicUsize>,
    staged: Arc<StagedMcpEnv>,
) -> (Arc<FfiMcpAdder>, Arc<SecretVault>) {
    let database = dir.path().join("tether.db");
    Store::open(&database).unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").display().to_string(),
        Arc::new(PlainPlatform),
    );
    let manager = McpManager::with_transport_factory(Vec::new(), factory(calls));
    let adder = FfiMcpAdder::new(
        &database,
        Arc::clone(&vault),
        manager,
        staged,
        Arc::new(|| true),
    );
    (Arc::new(adder), vault)
}

fn save_server(dir: &tempfile::TempDir, url: &str) -> McpServerRecord {
    Store::open(dir.path().join("tether.db").as_path())
        .unwrap()
        .create_mcp_server("docs", url, true, 1)
        .unwrap()
}

fn stage(staged: &StagedMcpEnv, value: &str) {
    staged
        .stage(
            "call",
            vec![("Authorization".into(), Secret::from_text(value))],
        )
        .unwrap();
}

fn header_request(approved_address: Option<String>) -> McpUpdateRequest {
    McpUpdateRequest {
        name: "docs".into(),
        approved_address,
        rename_to: None,
        url: None,
        command: None,
        args: None,
        secret_headers: Some(vec![McpHeaderSpec {
            name: "Authorization".into(),
            prefix: "Bearer ".into(),
        }]),
        env_names: None,
    }
}

fn prepared_header_request(adder: &Arc<FfiMcpAdder>) -> McpUpdateRequest {
    let handler = McpAddHandler::new(Arc::clone(adder) as Arc<dyn McpServerAdder>);
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let call = handler
        .prepare(
            "mcp_update_server",
            r#"{"name":"docs","secret_headers":[{"name":"Authorization","prefix":"Bearer "}]}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    serde_json::from_value(call.payload).unwrap()
}

async fn run_update(
    adder: &FfiMcpAdder,
    request: McpUpdateRequest,
) -> Result<tether_engine::McpAddOutcome, String> {
    crate::mcp_add_update::update(
        adder,
        request,
        &ToolCallId::new("call"),
        CancellationToken::new(),
    )
    .await
}

#[tokio::test]
async fn stale_approval_rejects_before_secret_write_or_network_test() {
    let dir = tempfile::tempdir().unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (adder, vault) = setup(&dir, Arc::clone(&calls), Arc::clone(&staged));
    let server = save_server(&dir, "https://a.test/mcp");
    let request = prepared_header_request(&adder);
    let store = Store::open(&dir.path().join("tether.db")).unwrap();
    store
        .update_mcp_server(
            &server.id,
            &McpServerUpdate {
                name: "docs".into(),
                url: "https://b.test/mcp".into(),
                command: None,
                args_json: None,
                headers: Vec::new(),
                env: Vec::new(),
                url_secrets: Vec::new(),
            },
        )
        .unwrap();
    let before = store.load_mcp_server(&server.id).unwrap().unwrap();
    stage(&staged, "new-key");

    let error = run_update(&adder, request).await.unwrap_err();

    assert_eq!(
        error,
        "The saved server changed after you approved it. Ask again."
    );
    assert_eq!(
        Store::open(&dir.path().join("tether.db"))
            .unwrap()
            .load_mcp_server(&server.id)
            .unwrap()
            .unwrap(),
        before
    );
    assert_eq!(vault.store.references().unwrap().len(), 0);
    assert!(staged.take("call").is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn header_only_update_succeeds_when_the_saved_address_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (adder, vault) = setup(&dir, Arc::clone(&calls), Arc::clone(&staged));
    let server = save_server(&dir, "https://a.test/mcp");
    stage(&staged, "new-key");

    let outcome = run_update(&adder, header_request(Some("https://a.test/mcp".into())))
        .await
        .unwrap();

    assert_eq!(outcome.test, McpTestOutcome::Passed);
    let headers = Store::open(&dir.path().join("tether.db"))
        .unwrap()
        .mcp_server_headers(&server.id)
        .unwrap();
    assert_eq!(
        vault.reveal(&headers[0].secret_ref).unwrap(),
        Some("Bearer new-key".into())
    );
    assert!(staged.take("call").is_none());
    assert!(calls.load(Ordering::SeqCst) > 0);
}

#[tokio::test]
async fn missing_approval_address_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (adder, vault) = setup(&dir, calls, Arc::clone(&staged));
    save_server(&dir, "https://a.test/mcp");
    stage(&staged, "new-key");

    let error = run_update(&adder, header_request(None)).await.unwrap_err();

    assert_eq!(
        error,
        "The saved server changed after you approved it. Ask again."
    );
    assert_eq!(vault.store.references().unwrap().len(), 0);
    assert!(staged.take("call").is_none());
}

#[tokio::test]
async fn replacing_a_server_with_the_same_name_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let staged = Arc::new(StagedMcpEnv::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (adder, vault) = setup(&dir, calls, Arc::clone(&staged));
    let old = save_server(&dir, "https://a.test/mcp");
    let request = prepared_header_request(&adder);
    let store = Store::open(&dir.path().join("tether.db")).unwrap();
    store.delete_mcp_server(&old.id).unwrap();
    let replacement = store
        .create_mcp_server("docs", "https://b.test/mcp", true, 2)
        .unwrap();
    stage(&staged, "new-key");

    let error = run_update(&adder, request).await.unwrap_err();

    assert_eq!(
        error,
        "The saved server changed after you approved it. Ask again."
    );
    assert_eq!(
        Store::open(&dir.path().join("tether.db"))
            .unwrap()
            .load_mcp_server(&replacement.id)
            .unwrap()
            .unwrap()
            .url,
        "https://b.test/mcp"
    );
    assert_eq!(vault.store.references().unwrap().len(), 0);
    assert!(staged.take("call").is_none());
}
