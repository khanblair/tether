use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tether_mcp::{
    BearerFuture, BearerProvider, BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport,
    OAuthTransport, Secret,
};
use tether_types::{SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::super::McpServerStatus;
use super::super::add::{McpAddOutcome, McpServerAdder, McpTestOutcome};
use super::super::{McpAddHandler, McpManager, McpServerDefinition, McpTransportFactory};
use crate::BoxFuture;
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};

struct RecordingTransport {
    replies: Mutex<VecDeque<HttpReply>>,
    requests: Mutex<Vec<HttpPost>>,
    deletes: AtomicUsize,
}

impl RecordingTransport {
    fn new(replies: Vec<HttpReply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            requests: Mutex::new(Vec::new()),
            deletes: AtomicUsize::new(0),
        })
    }
}

impl McpTransport for RecordingTransport {
    fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
        self.requests.lock().unwrap().push(request);
        let reply =
            self.replies
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| tether_mcp::McpError::Network {
                    server: "fake".into(),
                    message: "script ended".into(),
                });
        Box::pin(async move { reply })
    }

    fn delete(&self, _request: HttpDelete) -> tether_mcp::TransportFuture {
        self.deletes.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

struct FixedBearer;

impl BearerProvider for FixedBearer {
    fn token(&self, _force_refresh: bool) -> BearerFuture {
        Box::pin(async { Ok(Some(Secret::from_text("fake-token"))) })
    }
}

#[tokio::test]
async fn bearer_definition_adds_authorization_to_recorded_requests() {
    let transport = RecordingTransport::new(healthy_replies("read"));
    let manager = manager_with(
        transport.clone(),
        http_definition(Some(fixed_bearer())),
        None,
    );

    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();

    assert!(has_header(
        &transport.requests.lock().unwrap()[0],
        "Bearer fake-token"
    ));
}

#[tokio::test]
async fn definition_without_bearer_does_not_add_authorization() {
    let transport = RecordingTransport::new(healthy_replies("read"));
    let manager = manager_with(transport.clone(), http_definition(None), None);

    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();

    assert!(
        !transport.requests.lock().unwrap()[0]
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("authorization"))
    );
}

#[tokio::test]
async fn oauth_wrap_uses_the_saved_origin() {
    let inner = RecordingTransport::new(vec![empty_reply(200)]);
    let transport = OAuthTransport::new(
        inner.clone(),
        fixed_bearer(),
        "https://saved.example.test:8443",
    );

    transport
        .post(HttpPost {
            url: "https://other.example.test:8443/mcp".into(),
            headers: Vec::new(),
            body: Vec::new(),
        })
        .await
        .unwrap();

    assert!(
        !inner.requests.lock().unwrap()[0]
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("authorization"))
    );
}

#[tokio::test]
async fn bearer_changes_reset_the_session_and_call_the_factory_again() {
    let transport = RecordingTransport::new(
        healthy_replies("read")
            .into_iter()
            .chain(healthy_replies("read"))
            .chain(healthy_replies("read"))
            .collect(),
    );
    let factory_calls = Arc::new(AtomicUsize::new(0));
    let manager = manager_with(
        transport.clone(),
        http_definition(None),
        Some(Arc::clone(&factory_calls)),
    );
    refresh_and_count(&manager, &factory_calls, 1).await;
    let first_stamp = manager.config_stamp("server-1").unwrap();

    manager
        .upsert(http_definition(Some(fixed_bearer())))
        .await
        .unwrap();
    assert_ne!(manager.config_stamp("server-1").unwrap(), first_stamp);
    assert_session_reset(&manager).await;
    refresh_and_count(&manager, &factory_calls, 2).await;

    manager.upsert(http_definition(None)).await.unwrap();
    assert_session_reset(&manager).await;
    refresh_and_count(&manager, &factory_calls, 3).await;
}

async fn refresh_and_count(manager: &McpManager, calls: &AtomicUsize, expected: usize) {
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), expected);
}

async fn assert_session_reset(manager: &McpManager) {
    assert!(
        manager
            .slot("server-1")
            .unwrap()
            .lock()
            .await
            .session
            .is_none()
    );
}

#[tokio::test]
async fn connect_challenge_sets_needs_sign_in_without_saved_keys() {
    let transport = RecordingTransport::new(vec![challenge_reply()]);
    let manager = manager_with(transport, http_definition(None), None);

    assert!(
        manager
            .refresh("server-1", &CancellationToken::new())
            .await
            .is_err()
    );
    assert_eq!(
        manager.status("server-1"),
        Some(McpServerStatus::NeedsSignIn)
    );
}

#[tokio::test]
async fn connect_challenge_with_a_saved_header_stays_failed() {
    let transport = RecordingTransport::new(vec![challenge_reply()]);
    let mut definition = http_definition(None);
    definition.headers = vec![("Authorization".into(), Secret::from_text("fake-key"))];
    let manager = manager_with(transport, definition, None);

    assert!(
        manager
            .refresh("server-1", &CancellationToken::new())
            .await
            .is_err()
    );
    assert!(matches!(
        manager.status("server-1"),
        Some(McpServerStatus::Failed(_))
    ));
}

#[tokio::test]
async fn tool_challenge_returns_fixed_sign_in_text_and_status() {
    let transport = RecordingTransport::new(
        healthy_replies("read")
            .into_iter()
            .chain([challenge_reply()])
            .collect(),
    );
    let manager = manager_with(transport, http_definition(None), None);
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();

    let error = manager
        .call("server-1", "read", "{}", &CancellationToken::new())
        .await
        .unwrap_err();

    assert_eq!(
        error,
        "The MCP server needs sign in. Open Settings, MCP servers, and tap Sign in."
    );
    assert_eq!(
        manager.status("server-1"),
        Some(McpServerStatus::NeedsSignIn)
    );
}

#[tokio::test]
async fn listing_challenge_sets_needs_sign_in() {
    // The server accepts the handshake, then refuses the tool list with a challenge.
    let mut replies = healthy_replies("read");
    replies.truncate(2);
    replies.push(challenge_reply());
    let transport = RecordingTransport::new(replies);
    let manager = manager_with(transport, http_definition(None), None);

    assert!(
        manager
            .refresh("server-1", &CancellationToken::new())
            .await
            .is_err()
    );
    assert_eq!(
        manager.status("server-1"),
        Some(McpServerStatus::NeedsSignIn)
    );
}

#[tokio::test]
async fn connect_without_a_challenge_stays_failed() {
    let transport = RecordingTransport::new(vec![empty_reply(401)]);
    let manager = manager_with(transport, http_definition(None), None);

    assert!(
        manager
            .refresh("server-1", &CancellationToken::new())
            .await
            .is_err()
    );
    assert!(matches!(
        manager.status("server-1"),
        Some(McpServerStatus::Failed(_))
    ));
}

#[tokio::test]
async fn add_and_update_need_sign_in_outputs_are_fixed() {
    let handler = McpAddHandler::new(Arc::new(NeedsSignInAdder));
    let specs = handler.specs();
    for name in ["mcp_add_server", "mcp_update_server"] {
        let description = &specs
            .iter()
            .find(|spec| spec.name == name)
            .unwrap()
            .description;
        assert!(!description.contains("OAuth-only"));
        assert!(!description.contains("Refuse OAuth"));
        assert!(description.contains("needs sign in"));
        assert!(description.contains("added without a key"));
    }

    let add_call = prepare(
        &handler,
        "mcp_add_server",
        r#"{"name":"docs","url":"https://example.test/mcp"}"#,
    );
    let update_call = prepare(
        &handler,
        "mcp_update_server",
        r#"{"name":"docs","rename_to":"manuals"}"#,
    );
    assert_eq!(
        execute(&handler, add_call).await.unwrap().text,
        saved_needs_sign_in_text()
    );
    assert_eq!(
        execute(&handler, update_call).await.unwrap().text,
        saved_needs_sign_in_text()
    );
}

struct NeedsSignInAdder;

impl McpServerAdder for NeedsSignInAdder {
    fn stdio_available(&self) -> bool {
        true
    }

    fn list_servers(&self) -> Vec<super::super::McpServerSummary> {
        Vec::new()
    }

    fn add_server<'a>(
        &'a self,
        _request: super::super::McpAddRequest,
        _tool_call_id: &'a ToolCallId,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<McpAddOutcome, String>> {
        Box::pin(async { Ok(needs_sign_in_outcome()) })
    }

    fn update_server<'a>(
        &'a self,
        _request: super::super::McpUpdateRequest,
        _tool_call_id: &'a ToolCallId,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<McpAddOutcome, String>> {
        Box::pin(async { Ok(needs_sign_in_outcome()) })
    }

    fn saved_address(&self, _name: &str) -> Option<String> {
        Some("https://example.test/mcp".into())
    }
}

fn needs_sign_in_outcome() -> McpAddOutcome {
    McpAddOutcome {
        server_id: "server-1".into(),
        name: "docs".into(),
        tool_names: Vec::new(),
        test: McpTestOutcome::NeedsSignIn,
    }
}

fn saved_needs_sign_in_text() -> String {
    "Saved. This server needs sign in. Ask the person to open Settings, MCP servers, and tap Sign in. Do not ask for a token.".into()
}

fn prepare(handler: &McpAddHandler, name: &str, args: &str) -> PreparedCall {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    handler
        .prepare(name, args, &PrepareContext { guard: &guard })
        .unwrap()
}

async fn execute(handler: &McpAddHandler, call: PreparedCall) -> Result<ToolOutput, String> {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let session = SessionId::new("session");
    let id = ToolCallId::new("call");
    let mut before_edit = |_: &[PathBuf]| Ok(());
    handler
        .execute(
            call,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &id,
                cancel: CancellationToken::new(),
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
}

fn fixed_bearer() -> Arc<dyn BearerProvider> {
    Arc::new(FixedBearer)
}

fn http_definition(bearer: Option<Arc<dyn BearerProvider>>) -> McpServerDefinition {
    McpServerDefinition {
        id: "server-1".into(),
        name: "docs".into(),
        url: "https://saved.example.test:8443/mcp".into(),
        enabled: true,
        headers: Vec::new(),
        url_secrets: Vec::new(),
        secrets_missing: false,
        stdio: None,
        bearer,
        tool_settings: Vec::new(),
    }
}

fn manager_with(
    transport: Arc<RecordingTransport>,
    definition: McpServerDefinition,
    calls: Option<Arc<AtomicUsize>>,
) -> Arc<McpManager> {
    let calls = calls.unwrap_or_else(|| Arc::new(AtomicUsize::new(0)));
    let factory: McpTransportFactory = Arc::new(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(transport.clone() as Arc<dyn McpTransport>)
    });
    McpManager::with_transport_factory(vec![definition], factory)
}

fn healthy_replies(tool: &str) -> Vec<HttpReply> {
    vec![
        json_reply(
            &serde_json::json!({
                "jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}
            }),
            vec![("mcp-session-id".into(), "fake-session".into())],
        ),
        empty_reply(202),
        json_reply(
            &serde_json::json!({
                "jsonrpc":"2.0","id":2,"result":{"tools":[{"name":tool,"inputSchema":{"type":"object"}}]}
            }),
            Vec::new(),
        ),
    ]
}

fn challenge_reply() -> HttpReply {
    empty_reply_with_headers(
        401,
        vec![(
            "WWW-Authenticate".into(),
            "Bearer resource_metadata=\"https://auth.example.test/meta\"".into(),
        )],
    )
}

fn has_header(request: &HttpPost, expected: &str) -> bool {
    request
        .headers
        .iter()
        .any(|(name, value)| name.eq_ignore_ascii_case("authorization") && value == expected)
}

fn json_reply(value: &serde_json::Value, headers: Vec<(String, String)>) -> HttpReply {
    HttpReply {
        status: 200,
        headers,
        body: BodyStream::from_chunks(vec![serde_json::to_vec(value).unwrap()]),
    }
}

fn empty_reply(status: u16) -> HttpReply {
    empty_reply_with_headers(status, Vec::new())
}

fn empty_reply_with_headers(status: u16, headers: Vec<(String, String)>) -> HttpReply {
    HttpReply {
        status,
        headers,
        body: BodyStream::from_chunks(Vec::new()),
    }
}
