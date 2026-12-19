use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio_util::sync::CancellationToken;

use super::*;

struct RecordingTransport {
    replies: Mutex<VecDeque<Result<HttpReply, McpError>>>,
    posts: Mutex<Vec<HttpPost>>,
}

impl RecordingTransport {
    fn new(replies: Vec<Result<HttpReply, McpError>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            posts: Mutex::new(Vec::new()),
        })
    }
}

impl McpTransport for RecordingTransport {
    fn post(&self, request: HttpPost) -> TransportFuture {
        self.posts.lock().unwrap().push(request);
        let reply = self.replies.lock().unwrap().pop_front().unwrap();
        Box::pin(async move { reply })
    }

    fn delete(&self, _request: HttpDelete) -> TransportFuture {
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
    HttpReply {
        status: 200,
        headers: vec![("mcp-session-id".into(), "session-1".into())],
        body: BodyStream::from_chunks(vec![
            br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#.to_vec(),
        ]),
    }
}

fn config(url: &str, value: &str) -> McpServerConfig {
    McpServerConfig {
        name: "docs".into(),
        url: url.into(),
        headers: Vec::new(),
        url_secrets: vec![("TOKEN".into(), Secret::from_text(value))],
    }
}

#[test]
fn url_secret_is_encoded_without_changing_path_or_query_structure() {
    let config = config(
        "https://example.test/path/${TOKEN}/leaf?one=1&two=${TOKEN}#frag",
        "a&#/?% space + =é",
    );

    assert_eq!(
        config.request_url().unwrap(),
        "https://example.test/path/a%26%23%2F%3F%25%20space%20%2B%20%3D%C3%A9/leaf?one=1&two=a%26%23%2F%3F%25%20space%20%2B%20%3D%C3%A9#frag"
    );
}

#[test]
fn url_secret_leaves_only_unreserved_ascii_bytes_unescaped() {
    let config = config("https://example.test/${TOKEN}", "AZaz09-._~");

    assert_eq!(
        config.request_url().unwrap(),
        "https://example.test/AZaz09-._~"
    );
}

#[test]
fn placeholders_in_scheme_host_or_port_are_rejected() {
    for (url, value) in [
        ("${TOKEN}://example.test/path", "https"),
        ("https://${TOKEN}.test/path", "example"),
        ("https://example.test:${TOKEN}/path", "443"),
    ] {
        assert!(config(url, value).validate().is_err(), "{url}");
    }
}

#[test]
fn stray_placeholder_start_is_rejected() {
    let config = McpServerConfig {
        name: "docs".into(),
        url: "https://example.test/path/${TOKEN".into(),
        headers: Vec::new(),
        url_secrets: Vec::new(),
    };

    assert!(config.validate().is_err());
}

#[test]
fn nine_distinct_url_secret_names_are_rejected() {
    let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
    let mut url = String::new();
    for name in names {
        url.push_str("/${");
        url.push_str(name);
        url.push('}');
    }
    let secrets = names
        .iter()
        .map(|name| ((*name).into(), Secret::from_text("value")))
        .collect();
    let config = McpServerConfig {
        name: "docs".into(),
        url: format!("https://example.test{url}"),
        headers: Vec::new(),
        url_secrets: secrets,
    };

    assert!(config.validate().is_err());
}

#[test]
fn eight_distinct_names_with_a_repeat_are_accepted() {
    let names = ["A", "B", "C", "D", "E", "F", "G", "H"];
    let mut url = String::new();
    for name in names {
        url.push_str("/${");
        url.push_str(name);
        url.push('}');
    }
    url.push_str("?again=${A}");
    let secrets = names
        .iter()
        .map(|name| ((*name).into(), Secret::from_text("value")))
        .collect();
    let config = McpServerConfig {
        name: "docs".into(),
        url: format!("https://example.test{url}"),
        headers: Vec::new(),
        url_secrets: secrets,
    };

    assert!(config.validate().is_ok());
    assert!(config.request_url().is_ok());
}

#[test]
fn one_url_secret_name_can_fill_more_than_one_placeholder() {
    let config = config("https://example.test/${TOKEN}/${TOKEN}", "value");

    assert!(config.validate().is_ok());
    assert_eq!(
        config.request_url().unwrap(),
        "https://example.test/value/value"
    );
}

#[test]
fn config_debug_shows_only_safe_url_parts_and_secret_names() {
    let config = config(
        "https://example.test/path/${TOKEN}?key=value",
        "secret-value",
    );

    let debug = format!("{config:?}");

    assert!(debug.contains("https://example.test"));
    assert!(debug.contains("TOKEN"));
    assert!(!debug.contains("/path"));
    assert!(!debug.contains("${TOKEN}"));
    assert!(!debug.contains("secret-value"));
}

#[tokio::test]
async fn request_uses_the_filled_url() {
    let transport = RecordingTransport::new(vec![Ok(initialize_reply()), Ok(empty_reply(202))]);
    let config = config("https://example.test/mcp/${TOKEN}", "a/b?c");

    McpSession::connect(config, transport.clone(), CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(
        transport.posts.lock().unwrap()[0].url,
        "https://example.test/mcp/a%2Fb%3Fc"
    );
}

#[tokio::test]
async fn http_failure_connect_failure_and_invalid_url_hide_the_secret() {
    for status in [500, 401] {
        let transport = RecordingTransport::new(vec![Ok(empty_reply(status))]);
        let result = McpSession::connect(
            config("https://example.test/mcp/${TOKEN}", "secret-value"),
            transport,
            CancellationToken::new(),
        )
        .await;
        assert!(matches!(
            result,
            Err(error) if !error.to_string().contains("secret-value")
        ));
    }

    let transport = RecordingTransport::new(vec![Err(McpError::Network {
        server: "docs".into(),
        message: "connection refused".into(),
    })]);
    let result = McpSession::connect(
        config("https://example.test/mcp/${TOKEN}", "secret-value"),
        transport,
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        result,
        Err(error) if !error.to_string().contains("secret-value")
    ));

    let result = McpSession::connect(
        config("https://example.test/${TOKEN", "secret-value"),
        RecordingTransport::new(Vec::new()),
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        result,
        Err(error) if !error.to_string().contains("secret-value")
    ));
}
