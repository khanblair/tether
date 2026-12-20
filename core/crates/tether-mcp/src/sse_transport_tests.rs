#![expect(
    clippy::excessive_nesting,
    reason = "Mock transport tests use small async blocks to control live streams."
)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::sse_transport::SseTransport;
use crate::{
    BodyStream, HttpDelete, HttpGet, HttpPost, HttpReply, McpError, McpServerConfig, McpSession,
    McpTransport, Secret, TransportFuture,
};

struct LiveMock {
    get_requests: Mutex<Vec<HttpGet>>,
    get_reply: Mutex<Option<Result<HttpReply, McpError>>>,
    posts: Mutex<Vec<HttpPost>>,
    post_replies: Mutex<VecDeque<HttpReply>>,
    gates: Mutex<VecDeque<oneshot::Receiver<()>>>,
    failing_posts: Mutex<usize>,
}

impl LiveMock {
    fn new(
        stream: HttpReply,
    ) -> (
        Arc<Self>,
        tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    ) {
        let (body, sender) = BodyStream::channel();
        let stream = HttpReply { body, ..stream };
        let mock = Arc::new(Self {
            get_requests: Mutex::new(Vec::new()),
            get_reply: Mutex::new(Some(Ok(stream))),
            posts: Mutex::new(Vec::new()),
            post_replies: Mutex::new(VecDeque::new()),
            gates: Mutex::new(VecDeque::new()),
            failing_posts: Mutex::new(0),
        });
        (mock, sender)
    }

    fn add_reply(&self, reply: HttpReply) {
        self.post_replies.lock().unwrap().push_back(reply);
    }

    fn add_gate(&self, receiver: oneshot::Receiver<()>) {
        self.gates.lock().unwrap().push_back(receiver);
    }
}

impl McpTransport for LiveMock {
    fn get(&self, request: HttpGet) -> TransportFuture {
        self.get_requests.lock().unwrap().push(request);
        let reply = self.get_reply.lock().unwrap().take().unwrap();
        Box::pin(async move { reply })
    }

    fn post(&self, request: HttpPost) -> TransportFuture {
        self.posts.lock().unwrap().push(request);
        {
            let mut failing = self.failing_posts.lock().unwrap();
            if *failing > 0 {
                *failing -= 1;
                return Box::pin(async {
                    Err(McpError::Network {
                        server: "mock".to_owned(),
                        message: "down".to_owned(),
                    })
                });
            }
        }
        let reply = self
            .post_replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| empty_reply(202));
        let gate = self.gates.lock().unwrap().pop_front();
        Box::pin(async move {
            if let Some(gate) = gate {
                drop(gate.await);
            }
            Ok(reply)
        })
    }

    fn delete(&self, _request: HttpDelete) -> TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

fn stream_reply() -> HttpReply {
    HttpReply {
        status: 200,
        headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
        body: BodyStream::from_chunks(Vec::new()),
    }
}

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}

fn request(id: Option<Value>, method: &str) -> HttpPost {
    let mut body = json!({"jsonrpc":"2.0","method":method});
    if let Some(id) = id {
        body["id"] = id;
    }
    HttpPost {
        url: "https://origin.test/mcp?token=secret".to_owned(),
        headers: vec![
            ("Accept".to_owned(), "application/json".to_owned()),
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Mcp-Session-Id".to_owned(), "session".to_owned()),
            ("MCP-Protocol-Version".to_owned(), "2025-06-18".to_owned()),
            ("Authorization".to_owned(), "key".to_owned()),
        ],
        body: serde_json::to_vec(&body).unwrap(),
    }
}

async fn assert_closed(sender: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>) {
    let closed = tokio::time::timeout(Duration::from_secs(2), sender.closed()).await;
    assert!(closed.is_ok(), "the reader stream was not closed");
}

fn event(name: &str, data: &str) -> Vec<u8> {
    format!("event: {name}\ndata: {data}\n\n").into_bytes()
}

async fn start_transport(
    endpoint: &str,
) -> (
    Arc<SseTransport>,
    Arc<LiveMock>,
    tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    tokio::task::JoinHandle<Result<HttpReply, McpError>>,
) {
    let (mock, sender) = LiveMock::new(stream_reply());
    let transport = Arc::new(SseTransport::new(
        mock.clone(),
        Duration::from_secs(1),
        "test server",
    ));
    let first = transport.clone();
    let task = tokio::spawn(async move { first.post(request(Some(json!(1)), "initialize")).await });
    sender.send(Ok(event("endpoint", endpoint))).await.unwrap();
    while mock.posts.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":1,"result":{}}"#,
        )))
        .await
        .unwrap();
    (transport, mock, sender, task)
}

#[tokio::test]
async fn endpoint_relative_and_absolute_same_origin_keep_headers() {
    for endpoint in ["/messages?session=1", "https://origin.test/messages"] {
        let (transport, mock, _sender, task) = start_transport(endpoint).await;
        assert_eq!(task.await.unwrap().unwrap().status, 200);
        let get = &mock.get_requests.lock().unwrap()[0];
        assert_eq!(get.url, "https://origin.test/mcp?token=secret");
        assert!(
            get.headers
                .iter()
                .any(|(name, value)| name == "Authorization" && value == "key")
        );
        assert_eq!(
            get.headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("accept"))
                .map(|(_, value)| value.as_str()),
            Some("text/event-stream")
        );
        assert!(
            !get.headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        );
        assert!(
            !get.headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("mcp-session-id"))
        );
        let post = &mock.posts.lock().unwrap()[0];
        assert!(post.url.starts_with("https://origin.test/messages"));
        assert_eq!(post.headers, request(Some(json!(1)), "initialize").headers);
        drop(transport);
    }
}

#[tokio::test]
async fn endpoint_on_another_origin_sends_no_post_or_secret() {
    for endpoint in [
        "https://other.test/messages?token=leak",
        "https://origin.test:444/messages",
        "http://origin.test/messages",
        "https://user:pass@origin.test/messages",
        "ftp://origin.test/messages",
        "http://origin.test:443/messages",
        "ftp://origin.test:443/messages",
    ] {
        let (mock, sender) = LiveMock::new(stream_reply());
        let transport = Arc::new(SseTransport::new(
            mock.clone(),
            Duration::from_secs(1),
            "safe server",
        ));
        let task = {
            let transport = transport.clone();
            tokio::spawn(async move { transport.post(request(Some(json!(1)), "initialize")).await })
        };
        sender.send(Ok(event("endpoint", endpoint))).await.unwrap();
        let error = task.await.unwrap().unwrap_err();
        let text = error.to_string();
        assert!(text.contains("another host"));
        assert!(!text.contains("origin.test"));
        assert!(!text.contains(endpoint));
        assert!(mock.posts.lock().unwrap().is_empty());
        drop(transport);
        assert_closed(&sender).await;
    }
}

#[tokio::test]
async fn responses_route_out_of_order_and_keep_json_ids_distinct() {
    let (transport, mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    let one = {
        let transport = transport.clone();
        tokio::spawn(async move { transport.post(request(Some(json!(1)), "one")).await })
    };
    let string_one = {
        let transport = transport.clone();
        tokio::spawn(async move { transport.post(request(Some(json!("1")), "string")).await })
    };
    tokio::task::yield_now().await;
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":"1","result":{"value":"string"}}"#,
        )))
        .await
        .unwrap();
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":1,"result":{"value":"number"}}"#,
        )))
        .await
        .unwrap();
    let first_body = read_body(one.await.unwrap().unwrap()).await;
    let second_body = read_body(string_one.await.unwrap().unwrap()).await;
    assert!(String::from_utf8_lossy(&first_body).contains("number"));
    assert!(String::from_utf8_lossy(&second_body).contains("string"));
    assert_eq!(mock.posts.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn response_can_arrive_before_post_returns_and_notification_returns_202() {
    let (transport, mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    let (gate_sender, gate_receiver) = oneshot::channel();
    mock.add_gate(gate_receiver);
    let call = {
        let transport = transport.clone();
        tokio::spawn(async move { transport.post(request(Some(json!(2)), "call")).await })
    };
    tokio::task::yield_now().await;
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":2,"result":{}}"#,
        )))
        .await
        .unwrap();
    gate_sender.send(()).unwrap();
    assert_eq!(call.await.unwrap().unwrap().status, 200);
    let notification = transport
        .post(request(None, "notifications/initialized"))
        .await
        .unwrap();
    assert_eq!(notification.status, 202);
}

#[tokio::test]
async fn non_success_get_and_post_statuses_are_returned() {
    let (body, _sender) = BodyStream::channel();
    let get_mock = Arc::new(LiveMock {
        get_requests: Mutex::new(Vec::new()),
        get_reply: Mutex::new(Some(Ok(HttpReply {
            status: 405,
            headers: Vec::new(),
            body,
        }))),
        posts: Mutex::new(Vec::new()),
        post_replies: Mutex::new(VecDeque::new()),
        gates: Mutex::new(VecDeque::new()),
        failing_posts: Mutex::new(0),
    });
    let get_transport = SseTransport::new(get_mock, Duration::from_secs(1), "server");
    assert_eq!(
        get_transport
            .post(request(Some(json!(1)), "initialize"))
            .await
            .unwrap()
            .status,
        405
    );

    let (transport, mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    mock.add_reply(empty_reply(500));
    assert_eq!(
        transport
            .post(request(Some(json!(2)), "call"))
            .await
            .unwrap()
            .status,
        500
    );
    drop(sender);
}

#[tokio::test]
async fn stream_end_fails_waiters_and_later_calls() {
    let (transport, _mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    let waiting = {
        let transport = transport.clone();
        tokio::spawn(async move { transport.post(request(Some(json!(2)), "call")).await })
    };
    drop(sender);
    assert!(matches!(
        waiting.await.unwrap(),
        Err(McpError::Network { message, .. }) if message == "the event stream ended"
    ));
    assert!(matches!(
        transport.post(request(Some(json!(3)), "later")).await,
        Err(McpError::Network { message, .. }) if message == "the event stream ended"
    ));
}

#[tokio::test]
async fn stream_end_before_endpoint_is_a_protocol_error() {
    let (body, sender) = BodyStream::channel();
    let mock = Arc::new(LiveMock {
        get_requests: Mutex::new(Vec::new()),
        get_reply: Mutex::new(Some(Ok(HttpReply {
            status: 200,
            headers: Vec::new(),
            body,
        }))),
        posts: Mutex::new(Vec::new()),
        post_replies: Mutex::new(VecDeque::new()),
        gates: Mutex::new(VecDeque::new()),
        failing_posts: Mutex::new(0),
    });
    let transport = SseTransport::new(mock, Duration::from_secs(1), "server");
    let task =
        tokio::spawn(async move { transport.post(request(Some(json!(1)), "initialize")).await });
    drop(sender);
    assert!(matches!(
        task.await.unwrap(),
        Err(McpError::Protocol { message, .. })
            if message == "the event stream ended before the endpoint"
    ));
}

#[tokio::test]
async fn endpoint_and_response_waits_time_out() {
    let (mock, _sender) = LiveMock::new(stream_reply());
    let transport = SseTransport::new(mock, Duration::from_millis(10), "server");
    assert!(matches!(
        transport.post(request(Some(json!(1)), "initialize")).await,
        Err(McpError::Timeout { .. })
    ));

    let (mock, sender) = LiveMock::new(stream_reply());
    let transport = Arc::new(SseTransport::new(
        mock.clone(),
        Duration::from_millis(10),
        "server",
    ));
    let first_transport = transport.clone();
    let first = tokio::spawn(async move {
        first_transport
            .post(request(Some(json!(1)), "initialize"))
            .await
    });
    sender
        .send(Ok(event("endpoint", "/messages")))
        .await
        .unwrap();
    while mock.posts.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":1,"result":{}}"#,
        )))
        .await
        .unwrap();
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    let result = transport.post(request(Some(json!(2)), "call")).await;
    assert!(matches!(result, Err(McpError::Timeout { .. })));
    drop(sender);
}

#[tokio::test]
async fn no_more_than_64_waiters_are_registered() {
    let (transport, _mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    let mut calls = Vec::new();
    for id in 2..=66 {
        let transport = transport.clone();
        calls.push(tokio::spawn(async move {
            transport.post(request(Some(json!(id)), "call")).await
        }));
    }
    tokio::task::yield_now().await;
    let mut refused = 0;
    for call in calls {
        if matches!(
            call.await.unwrap(),
            Err(McpError::Protocol { message, .. }) if message == "too many pending requests"
        ) {
            refused += 1;
        }
    }
    assert_eq!(refused, 1);
    drop(sender);
}

#[tokio::test]
async fn failed_posts_do_not_use_up_the_waiter_slots() {
    let (transport, mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    *mock.failing_posts.lock().unwrap() = 70;
    for id in 2..72 {
        let result = transport.post(request(Some(json!(id)), "call")).await;
        assert!(matches!(result, Err(McpError::Network { .. })));
    }
    let next = transport.clone();
    let call = tokio::spawn(async move { next.post(request(Some(json!(900)), "call")).await });
    while mock.posts.lock().unwrap().len() < 72 {
        tokio::task::yield_now().await;
    }
    sender
        .send(Ok(event(
            "message",
            r#"{"jsonrpc":"2.0","id":900,"result":{}}"#,
        )))
        .await
        .unwrap();
    assert_eq!(call.await.unwrap().unwrap().status, 200);
}

#[tokio::test]
async fn dropping_transport_closes_the_reader_stream() {
    let (transport, _mock, sender, first) = start_transport("/messages").await;
    assert_eq!(first.await.unwrap().unwrap().status, 200);
    drop(transport);
    assert_closed(&sender).await;
}

struct FallbackMock {
    statuses: Mutex<VecDeque<u16>>,
    gets: Mutex<Vec<HttpGet>>,
}

struct SessionSseMock {
    get_requests: Mutex<Vec<HttpGet>>,
    get_reply: Mutex<Option<HttpReply>>,
    posts: Mutex<Vec<HttpPost>>,
    deletes: Mutex<Vec<HttpDelete>>,
    initial_statuses: Mutex<VecDeque<u16>>,
    sender: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
}

impl SessionSseMock {
    fn new() -> (
        Arc<Self>,
        tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    ) {
        let (body, sender) = BodyStream::channel();
        let mock = Arc::new(Self {
            get_requests: Mutex::new(Vec::new()),
            get_reply: Mutex::new(Some(HttpReply {
                status: 200,
                headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
                body,
            })),
            posts: Mutex::new(Vec::new()),
            deletes: Mutex::new(Vec::new()),
            initial_statuses: Mutex::new(VecDeque::from([405, 405])),
            sender: sender.clone(),
        });
        (mock, sender)
    }
}

impl McpTransport for SessionSseMock {
    fn get(&self, request: HttpGet) -> TransportFuture {
        self.get_requests.lock().unwrap().push(request);
        let reply = self.get_reply.lock().unwrap().take().unwrap();
        Box::pin(async move { Ok(reply) })
    }

    fn post(&self, request: HttpPost) -> TransportFuture {
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        self.posts.lock().unwrap().push(request);
        if let Some(status) = self.initial_statuses.lock().unwrap().pop_front() {
            return Box::pin(async move { Ok(empty_reply(status)) });
        }
        let method = body
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(id) = body.get("id") {
            let result = match method {
                "initialize" => json!({"protocolVersion":"2025-06-18"}),
                "tools/list" => json!({"tools":[{"name":"read","inputSchema":{"type":"object"}}]}),
                "tools/call" => json!({"content":[{"type":"text","text":"ok"}]}),
                _ => json!({}),
            };
            let message = json!({"jsonrpc":"2.0","id":id,"result":result});
            let sender = self.sender.clone();
            let data = event("message", &message.to_string());
            drop(sender.try_send(Ok(data)));
        }
        Box::pin(async { Ok(empty_reply(202)) })
    }

    fn delete(&self, request: HttpDelete) -> TransportFuture {
        self.deletes.lock().unwrap().push(request);
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

impl FallbackMock {
    fn new(status: u16) -> Arc<Self> {
        Arc::new(Self {
            statuses: Mutex::new(VecDeque::from([status, status])),
            gets: Mutex::new(Vec::new()),
        })
    }
}

impl McpTransport for FallbackMock {
    fn get(&self, request: HttpGet) -> TransportFuture {
        self.gets.lock().unwrap().push(request);
        Box::pin(async {
            Err(McpError::Network {
                server: "mock".into(),
                message: "unexpected GET".into(),
            })
        })
    }

    fn post(&self, _request: HttpPost) -> TransportFuture {
        let status = self.statuses.lock().unwrap().pop_front().unwrap_or(500);
        Box::pin(async move { Ok(empty_reply(status)) })
    }

    fn delete(&self, _request: HttpDelete) -> TransportFuture {
        Box::pin(async { Ok(empty_reply(405)) })
    }
}

fn session_config() -> McpServerConfig {
    McpServerConfig {
        name: "fallback server".to_owned(),
        url: "https://origin.test/mcp".to_owned(),
        headers: vec![("Authorization".to_owned(), Secret::from_text("key"))],
        url_secrets: Vec::new(),
    }
}

#[tokio::test]
async fn sse_is_tried_only_for_400_404_405() {
    for status in [400, 404, 405] {
        let mock = FallbackMock::new(status);
        let result =
            McpSession::connect(session_config(), mock.clone(), CancellationToken::new()).await;
        assert!(matches!(result, Err(McpError::Http { status: actual, .. }) if actual == status));
        assert_eq!(mock.gets.lock().unwrap().len(), 1);
    }
    for status in [401, 403, 415, 422, 429, 500] {
        let mock = FallbackMock::new(status);
        let result =
            McpSession::connect(session_config(), mock.clone(), CancellationToken::new()).await;
        assert!(matches!(result, Err(McpError::Http { status: actual, .. }) if actual == status));
        assert!(mock.gets.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn sse_session_connects_lists_calls_pings_and_closes_without_delete() {
    let (mock, sender) = SessionSseMock::new();
    let url = "https://sse-origin.test/mcp";
    let config = McpServerConfig {
        name: "SSE session".to_owned(),
        url: url.to_owned(),
        headers: vec![("Authorization".to_owned(), Secret::from_text("key"))],
        url_secrets: Vec::new(),
    };
    let connecting = tokio::spawn(McpSession::connect(
        config,
        mock.clone(),
        CancellationToken::new(),
    ));
    while mock.get_requests.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    sender
        .send(Ok(event("endpoint", "/messages?session=1")))
        .await
        .unwrap();
    let mut session = connecting.await.unwrap().unwrap();
    let cancel = CancellationToken::new();
    assert_eq!(session.list_tools(&cancel).await.unwrap().tools.len(), 1);
    assert_eq!(
        session.call_tool("read", "{}", &cancel).await.unwrap().text,
        "ok"
    );
    session.ping(&cancel).await.unwrap();
    session.close().await.unwrap();
    assert_sse_session_headers(&mock, url);
    assert_sse_session_posts(&mock);
}

fn assert_sse_session_headers(mock: &SessionSseMock, url: &str) {
    assert!(mock.deletes.lock().unwrap().is_empty());
    assert!(!crate::era_cache::contains_url(url));
    let get = &mock.get_requests.lock().unwrap()[0];
    assert!(
        get.headers
            .iter()
            .any(|(name, value)| name == "Authorization" && value == "key")
    );
    assert!(
        !get.headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("mcp-protocol-version"))
    );
}

fn assert_sse_session_posts(mock: &SessionSseMock) {
    let posts = mock.posts.lock().unwrap();
    assert!(posts.iter().skip(2).all(|post| {
        post.url
            .starts_with("https://sse-origin.test/messages?session=1")
    }));
    assert!(posts.iter().skip(2).all(|post| {
        post.headers
            .iter()
            .any(|(name, value)| name == "Authorization" && value == "key")
    }));
}

struct PendingMock {
    gets: Mutex<Vec<HttpGet>>,
    error: Option<McpError>,
}

impl McpTransport for PendingMock {
    fn get(&self, request: HttpGet) -> TransportFuture {
        self.gets.lock().unwrap().push(request);
        Box::pin(async {
            Err(McpError::Network {
                server: "mock".into(),
                message: "unexpected GET".into(),
            })
        })
    }

    fn post(&self, _request: HttpPost) -> TransportFuture {
        match &self.error {
            Some(error) => {
                let error = match error {
                    McpError::Network { server, message } => McpError::Network {
                        server: server.clone(),
                        message: message.clone(),
                    },
                    _ => McpError::Network {
                        server: "mock".into(),
                        message: "network".into(),
                    },
                };
                Box::pin(async move { Err(error) })
            }
            None => Box::pin(std::future::pending()),
        }
    }

    fn delete(&self, _request: HttpDelete) -> TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

#[tokio::test]
async fn an_sse_session_never_enters_the_era_cache() {
    let (mock, sender) = SessionSseMock::new();
    let connecting = tokio::spawn(McpSession::connect(
        session_config(),
        mock.clone(),
        CancellationToken::new(),
    ));
    while mock.get_requests.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    sender
        .send(Ok(event("endpoint", "/messages?session=1")))
        .await
        .unwrap();
    let mut session = connecting.await.unwrap().unwrap();
    assert!(session.is_sse);

    crate::modern::enable(&mut session);

    assert!(!crate::era_cache::contains_url("https://origin.test/mcp"));
}

#[tokio::test]
async fn timeout_cancel_and_network_failure_do_not_try_sse() {
    let pending = Arc::new(PendingMock {
        gets: Mutex::new(Vec::new()),
        error: None,
    });
    let result = McpSession::connect_server_with_timeout(
        crate::McpServer::Http(session_config()),
        crate::McpConnection::Http(pending.clone()),
        CancellationToken::new(),
        Duration::from_millis(10),
    )
    .await;
    assert!(matches!(result, Err(McpError::Timeout { .. })));
    assert!(pending.gets.lock().unwrap().is_empty());

    let cancelled = FallbackMock::new(400);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = McpSession::connect(session_config(), cancelled.clone(), cancel).await;
    assert!(matches!(result, Err(McpError::Cancelled { .. })));
    assert!(cancelled.gets.lock().unwrap().is_empty());

    let network = Arc::new(PendingMock {
        gets: Mutex::new(Vec::new()),
        error: Some(McpError::Network {
            server: "mock".into(),
            message: "offline".into(),
        }),
    });
    let result =
        McpSession::connect(session_config(), network.clone(), CancellationToken::new()).await;
    assert!(matches!(result, Err(McpError::Network { .. })));
    assert!(network.gets.lock().unwrap().is_empty());
}

async fn read_body(mut reply: HttpReply) -> Vec<u8> {
    let mut body = Vec::new();
    while let Some(chunk) = reply.body.next_chunk().await.unwrap() {
        body.extend_from_slice(&chunk);
    }
    body
}
