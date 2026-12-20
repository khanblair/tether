use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::modern::mcp_name;
use crate::{
    BodyStream, HttpDelete, HttpPost, HttpReply, McpConnection, McpError, McpServer,
    McpServerConfig, McpSession,
};
use crate::{McpTransport, Secret, TransportFuture};

#[derive(Clone)]
pub(crate) enum InitializeReply {
    Fast,
    FastWithStatus(u16),
    Plain(u16),
    ErrorBody(u16),
    MissingVersion,
    Legacy,
}

#[derive(Clone)]
pub(crate) enum DiscoverReply {
    Supported(Vec<String>),
    Failed(u16),
}

pub(crate) struct ModernMock {
    initialize: InitializeReply,
    discover: DiscoverReply,
    result_type: Option<String>,
    pending_method: Option<&'static str>,
    posts: Mutex<Vec<HttpPost>>,
    deletes: Mutex<Vec<HttpDelete>>,
    call_started: Notify,
    modern_statuses: Mutex<Vec<u16>>,
}

impl ModernMock {
    pub(crate) fn new(initialize: InitializeReply, discover: DiscoverReply) -> Self {
        Self {
            initialize,
            discover,
            result_type: None,
            pending_method: None,
            posts: Mutex::new(Vec::new()),
            deletes: Mutex::new(Vec::new()),
            call_started: Notify::new(),
            modern_statuses: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn add_modern_status(&self, status: u16) {
        self.modern_statuses.lock().unwrap().push(status);
    }

    fn reply_for(&self, request: &Value, request_headers: &[(String, String)]) -> HttpReply {
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if method == "initialize" {
            return self.initialize_reply(request);
        }
        if method == "notifications/initialized" {
            return empty_reply(202);
        }
        if let Some(status) = self.modern_statuses.lock().unwrap().pop() {
            return empty_reply(status);
        }
        if let Err(message) = validate_modern(request, request_headers) {
            return json_reply(
                400,
                &json!({
                    "jsonrpc":"2.0",
                    "id":request.get("id"),
                    "error":{"code":-32020,"message":message}
                }),
            );
        }
        match method {
            "server/discover" => self.discover_reply(request),
            "tools/list" => json_reply(
                200,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "result":self.result_with_type(json!({"tools":[]}))
                }),
            ),
            "tools/call" => json_reply(
                200,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "result":self.result_with_type(json!({"content":[{"type":"text","text":"ok"}]}))
                }),
            ),
            "ping" => json_reply(
                200,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "result":self.result_with_type(json!({}))
                }),
            ),
            _ => empty_reply(202),
        }
    }

    fn initialize_reply(&self, request: &Value) -> HttpReply {
        match &self.initialize {
            InitializeReply::Fast => json_reply(
                400,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "error":{"code":-32022,"message":"unsupported","data":{"supported":["2026-07-28"]}}
                }),
            ),
            InitializeReply::FastWithStatus(status) => json_reply(
                *status,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "error":{"code":-32022,"message":"unsupported","data":{"supported":["2026-07-28"]}}
                }),
            ),
            InitializeReply::Plain(status) => empty_reply(*status),
            InitializeReply::ErrorBody(status) => json_reply(
                *status,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "error":{"code":-32000,"message":"refused"}
                }),
            ),
            InitializeReply::MissingVersion => json_reply(
                200,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),"result":{}
                }),
            ),
            InitializeReply::Legacy => HttpReply {
                status: 200,
                headers: vec![("Mcp-Session-Id".to_owned(), "legacy".to_owned())],
                body: BodyStream::from_chunks(vec![
                    serde_json::to_vec(&json!({
                        "jsonrpc":"2.0","id":request.get("id"),
                        "result":{"protocolVersion":"2025-06-18"}
                    }))
                    .unwrap(),
                ]),
            },
        }
    }

    fn discover_reply(&self, request: &Value) -> HttpReply {
        match &self.discover {
            DiscoverReply::Supported(versions) => json_reply(
                200,
                &json!({
                    "jsonrpc":"2.0","id":request.get("id"),
                    "result":{"resultType":"complete","supportedVersions":versions}
                }),
            ),
            DiscoverReply::Failed(status) => empty_reply(*status),
        }
    }

    fn result_with_type(&self, mut result: Value) -> Value {
        if let Some(result_type) = &self.result_type {
            result["resultType"] = Value::String(result_type.clone());
        }
        result
    }
}

impl McpTransport for ModernMock {
    fn post(&self, request: HttpPost) -> TransportFuture {
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        let method = body
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.posts.lock().unwrap().push(request.clone());
        if self.pending_method == Some(method) && method == "tools/call" {
            self.call_started.notify_one();
        }
        if self.pending_method == Some(method) {
            return Box::pin(std::future::pending());
        }
        let reply = self.reply_for(&body, &request.headers);
        Box::pin(async move { Ok(reply) })
    }

    fn delete(&self, request: HttpDelete) -> TransportFuture {
        self.deletes.lock().unwrap().push(request);
        Box::pin(async { Ok(empty_reply(405)) })
    }
}

static CONFIG_ID: AtomicUsize = AtomicUsize::new(1);

fn config() -> McpServerConfig {
    let id = CONFIG_ID.fetch_add(1, Ordering::Relaxed);
    config_with_url(&format!("https://example.test/mcp/{id}"))
}

pub(crate) fn config_with_url(url: &str) -> McpServerConfig {
    McpServerConfig {
        name: "Modern Test Server".to_owned(),
        url: url.to_owned(),
        headers: vec![("Authorization".to_owned(), Secret::from_text("secret"))],
        url_secrets: Vec::new(),
    }
}

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}

fn json_reply(status: u16, value: &Value) -> HttpReply {
    HttpReply {
        status,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: BodyStream::from_chunks(vec![serde_json::to_vec(&value).unwrap()]),
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn validate_modern(request: &Value, headers: &[(String, String)]) -> Result<(), &'static str> {
    if header(headers, "MCP-Protocol-Version") != Some("2026-07-28") {
        return Err("bad protocol version header");
    }
    if header(headers, "Mcp-Method") != request.get("method").and_then(Value::as_str) {
        return Err("bad method header");
    }
    if header(headers, "Mcp-Session-Id").is_some() {
        return Err("session header is not allowed");
    }
    let Some(meta) = request.pointer("/params/_meta").and_then(Value::as_object) else {
        return Err("missing metadata");
    };
    if meta
        .get("io.modelcontextprotocol/protocolVersion")
        .and_then(Value::as_str)
        != Some("2026-07-28")
        || meta.get("io.modelcontextprotocol/clientInfo").is_none()
        || meta
            .get("io.modelcontextprotocol/clientCapabilities")
            .is_none()
    {
        return Err("bad metadata");
    }
    if request.get("method").and_then(Value::as_str) == Some("tools/call")
        && header(headers, "Mcp-Name") != request.pointer("/params/name").and_then(Value::as_str)
    {
        return Err("bad name header");
    }
    Ok(())
}

pub(crate) fn methods(mock: &ModernMock) -> Vec<String> {
    mock.posts
        .lock()
        .unwrap()
        .iter()
        .map(|request| {
            serde_json::from_slice::<Value>(&request.body).unwrap()["method"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

#[tokio::test]
async fn fast_path_uses_modern_list_and_call_without_session_work() {
    let mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    let mut session = McpSession::connect(config(), mock.clone(), CancellationToken::new())
        .await
        .unwrap();

    session.list_tools(&CancellationToken::new()).await.unwrap();
    let result = session
        .call_tool("get_weather", "{}", &CancellationToken::new())
        .await
        .unwrap();
    session.close().await.unwrap();

    assert_eq!(result.text, "ok");
    assert_eq!(
        methods(&mock),
        vec!["initialize", "tools/list", "tools/call"]
    );
    assert!(mock.deletes.lock().unwrap().is_empty());
    for request in mock.posts.lock().unwrap().iter().skip(1) {
        assert!(header(&request.headers, "Mcp-Session-Id").is_none());
        assert_eq!(header(&request.headers, "Authorization"), Some("secret"));
    }
}

#[tokio::test]
async fn modern_call_timeout_is_bounded() {
    let mut mock = ModernMock::new(InitializeReply::Fast, DiscoverReply::Failed(500));
    mock.pending_method = Some("tools/call");
    let mock = Arc::new(mock);
    let mut session = McpSession::connect(config(), mock, CancellationToken::new())
        .await
        .unwrap();
    session.set_timeout(Duration::from_millis(50));

    let result = tokio::time::timeout(
        Duration::from_secs(2),
        session.call_tool("get_weather", "{}", &CancellationToken::new()),
    )
    .await
    .expect("modern call should finish");

    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn modern_list_timeout_is_bounded() {
    let mut mock = ModernMock::new(InitializeReply::Fast, DiscoverReply::Failed(500));
    mock.pending_method = Some("tools/list");
    let mock = Arc::new(mock);
    let mut session = McpSession::connect(config(), mock, CancellationToken::new())
        .await
        .unwrap();
    session.set_timeout(Duration::from_millis(50));

    let result = tokio::time::timeout(
        Duration::from_secs(2),
        session.list_tools(&CancellationToken::new()),
    )
    .await
    .expect("modern list should finish");

    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn modern_discover_timeout_is_bounded_during_connect() {
    let mut mock = ModernMock::new(
        InitializeReply::Plain(400),
        DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
    );
    mock.pending_method = Some("server/discover");
    let mock = Arc::new(mock);
    let result = tokio::time::timeout(
        Duration::from_secs(2),
        McpSession::connect_server_with_timeout(
            McpServer::Http(config()),
            McpConnection::Http(mock),
            CancellationToken::new(),
            Duration::from_millis(50),
        ),
    )
    .await
    .expect("modern connect should finish");

    assert!(matches!(
        result,
        Err(McpError::Timeout { .. } | McpError::Http { status: 400, .. })
    ));
}

#[tokio::test]
async fn modern_initialize_timeout_is_bounded_during_connect() {
    let mut mock = ModernMock::new(InitializeReply::Fast, DiscoverReply::Failed(500));
    mock.pending_method = Some("initialize");
    let result = tokio::time::timeout(
        Duration::from_secs(2),
        McpSession::connect_server_with_timeout(
            McpServer::Http(config()),
            McpConnection::Http(Arc::new(mock)),
            CancellationToken::new(),
            Duration::from_millis(50),
        ),
    )
    .await
    .expect("modern connect should finish");

    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn plain_400_and_404_initialize_replies_probe_modern() {
    for status in [400, 404] {
        let mock = Arc::new(ModernMock::new(
            InitializeReply::Plain(status),
            DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
        ));
        let session = McpSession::connect(config(), mock.clone(), CancellationToken::new())
            .await
            .unwrap();

        assert_eq!(methods(&mock), vec!["initialize", "server/discover"]);
        assert_eq!(session.protocol_version, "2026-07-28");
    }
}

#[tokio::test]
async fn successful_initialize_without_version_probes_modern() {
    let mock = Arc::new(ModernMock::new(
        InitializeReply::MissingVersion,
        DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
    ));
    let session = McpSession::connect(config(), mock.clone(), CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(methods(&mock), vec!["initialize", "server/discover"]);
    assert_eq!(session.protocol_version, "2026-07-28");
}

#[tokio::test]
async fn unauthorized_and_server_failure_do_not_probe() {
    for status in [401, 500] {
        let mock = Arc::new(ModernMock::new(
            InitializeReply::Plain(status),
            DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
        ));
        let result = McpSession::connect(config(), mock.clone(), CancellationToken::new()).await;

        let error = result.err().unwrap();
        assert!(matches!(error, McpError::Http { status: actual, .. } if actual == status));
        let text = format!("{error:?}");
        assert!(!text.contains("example.test"));
        assert!(!text.contains("Authorization"));
        assert!(!text.contains("secret"));
        assert_eq!(methods(&mock), vec!["initialize"]);
    }
}

#[tokio::test]
async fn unauthorized_with_a_json_rpc_error_body_does_not_probe() {
    for status in [401, 403, 429, 500] {
        let mock = Arc::new(ModernMock::new(
            InitializeReply::ErrorBody(status),
            DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
        ));
        let result = McpSession::connect(config(), mock.clone(), CancellationToken::new()).await;

        let error = result.err().unwrap();
        assert!(matches!(error, McpError::Http { status: actual, .. } if actual == status));
        assert_eq!(methods(&mock), vec!["initialize"]);
    }
}

#[tokio::test]
async fn a_version_hint_on_a_non_protocol_failure_is_not_followed() {
    for status in [401, 403, 429, 500] {
        let mock = Arc::new(ModernMock::new(
            InitializeReply::FastWithStatus(status),
            DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
        ));
        let result = McpSession::connect(config(), mock.clone(), CancellationToken::new()).await;

        let error = result.err().unwrap();
        assert!(matches!(error, McpError::Http { status: actual, .. } if actual == status));
        assert_eq!(methods(&mock), vec!["initialize"]);
    }
}

#[tokio::test]
async fn failed_probe_returns_initialize_error() {
    let mock = Arc::new(ModernMock::new(
        InitializeReply::Plain(400),
        DiscoverReply::Failed(500),
    ));
    let result = McpSession::connect(config(), mock.clone(), CancellationToken::new()).await;

    assert!(matches!(result, Err(McpError::Http { status: 400, .. })));
}

#[tokio::test]
async fn newer_discovered_version_is_reported_without_server_text() {
    let mock = Arc::new(ModernMock::new(
        InitializeReply::Plain(400),
        DiscoverReply::Supported(vec!["2027-01-01".to_owned()]),
    ));
    let result = McpSession::connect(config(), mock, CancellationToken::new()).await;

    assert!(
        matches!(result, Err(McpError::Protocol { message, .. }) if message == "the server needs a newer MCP protocol version than Tether supports")
    );
}

#[tokio::test]
async fn result_type_controls_modern_tool_results() {
    for (result_type, expected) in [
        (
            Some("input_required"),
            "the server asked for input, which Tether does not support",
        ),
        (Some("bogus"), "unknown result type"),
    ] {
        let mut mock = ModernMock::new(InitializeReply::Fast, DiscoverReply::Failed(500));
        mock.result_type = result_type.map(str::to_owned);
        let mock = Arc::new(mock);
        let mut session = McpSession::connect(config(), mock, CancellationToken::new())
            .await
            .unwrap();

        let result = session
            .call_tool("get_weather", "{}", &CancellationToken::new())
            .await;

        assert!(matches!(result, Err(McpError::Protocol { message, .. }) if message == expected));
    }
}

#[tokio::test]
async fn modern_cancellation_posts_no_cancelled_notification() {
    let mut mock = ModernMock::new(InitializeReply::Fast, DiscoverReply::Failed(500));
    mock.pending_method = Some("tools/call");
    let mock = Arc::new(mock);
    let mut session = McpSession::connect(config(), mock.clone(), CancellationToken::new())
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    let call_cancel = cancel.clone();
    let call =
        tokio::spawn(async move { session.call_tool("get_weather", "{}", &call_cancel).await });
    mock.call_started.notified().await;
    cancel.cancel();

    assert!(matches!(
        call.await.unwrap(),
        Err(McpError::Cancelled { .. })
    ));
    assert!(!methods(&mock).contains(&"notifications/cancelled".to_owned()));
}

#[test]
fn non_ascii_names_use_encoded_mcp_name() {
    assert_eq!(mcp_name("café"), "=?base64?Y2Fmw6k=?=");
    assert_eq!(mcp_name("get_weather"), "get_weather");
}

#[tokio::test]
async fn legacy_initialize_does_not_send_discover() {
    let mock = Arc::new(ModernMock::new(
        InitializeReply::Legacy,
        DiscoverReply::Supported(vec!["2026-07-28".to_owned()]),
    ));
    let session = McpSession::connect(config(), mock.clone(), CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(session.protocol_version, "2025-06-18");
    assert_eq!(
        methods(&mock),
        vec!["initialize", "notifications/initialized"]
    );
}
