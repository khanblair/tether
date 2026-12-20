use super::parse_request_head;
use super::{ACCEPTED, ListenerError, LoopbackListener};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

#[test]
fn parses_the_request_line_and_host_without_decoding_the_query() {
    let request = b"GET /callback?state=a%2Bb&code=x+y HTTP/1.1\r\nHost: 127.0.0.1:4321\r\n\r\n";
    assert_eq!(
        parse_request_head(request),
        Some((
            "GET".into(),
            "/callback?state=a%2Bb&code=x+y".into(),
            "127.0.0.1:4321".into()
        ))
    );
}

#[test]
fn rejects_bad_request_heads_and_duplicate_hosts() {
    assert!(parse_request_head(b"POST /callback?x=y HTTP/1.1\r\n\r\n").is_none());
    assert!(
        parse_request_head(b"GET /callback?x=y HTTP/1.1\r\nHost: one\r\nHost: two\r\n\r\n")
            .is_none()
    );
    assert!(parse_request_head(b"GET /callback?x=y HTTP/1.1\r\n\r\n").is_none());
}

fn address(uri: &str) -> String {
    uri.strip_prefix("http://")
        .and_then(|value| value.strip_suffix("/callback"))
        .unwrap()
        .to_owned()
}

async fn request(uri: &str, target: &str, host: &str) -> String {
    let mut stream = TcpStream::connect(address(uri)).await.unwrap();
    stream
        .write_all(format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    String::from_utf8(response).unwrap()
}

#[tokio::test]
async fn loopback_accepts_a_redirect_and_returns_the_raw_query() {
    let listener = LoopbackListener::bind().await.unwrap();
    let uri = listener.redirect_uri();
    let host = address(&uri);
    let task = tokio::spawn(async move {
        listener
            .wait(
                Duration::from_secs(2),
                &CancellationToken::new(),
                &|query| query == "state=ok&code=a%2Bb",
            )
            .await
    });
    let response = request(&uri, "/callback?state=ok&code=a%2Bb", &host).await;
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("You can return to Tether."));
    assert_eq!(task.await.unwrap().unwrap(), "state=ok&code=a%2Bb");
}

#[tokio::test]
async fn loopback_rejects_wrong_path_and_host_then_continues() {
    let listener = LoopbackListener::bind().await.unwrap();
    let uri = listener.redirect_uri();
    let host = address(&uri);
    let task = tokio::spawn(async move {
        listener
            .wait(Duration::from_secs(2), &CancellationToken::new(), &|_| true)
            .await
    });
    assert!(
        request(&uri, "/wrong?state=no", &host)
            .await
            .starts_with("HTTP/1.1 404")
    );
    assert!(
        request(&uri, "/callback?state=no", "127.0.0.1:1")
            .await
            .starts_with("HTTP/1.1 404")
    );
    assert_eq!(
        request(&uri, "/callback?state=yes", &host).await,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\nContent-Length: 25\r\n\r\nYou can return to Tether."
    );
    assert_eq!(task.await.unwrap().unwrap(), "state=yes");
}

#[tokio::test]
#[expect(
    clippy::excessive_nesting,
    reason = "The test drives the bounded listener loop."
)]
async fn loopback_rejects_the_seventeenth_connection() {
    let listener = LoopbackListener::bind().await.unwrap();
    let uri = listener.redirect_uri();
    let host = address(&uri);
    let task = tokio::spawn(async move {
        listener
            .wait(Duration::from_secs(2), &CancellationToken::new(), &|_| {
                false
            })
            .await
    });
    for _ in 0..16 {
        let response = request(&uri, "/callback?state=no", &host).await;
        assert!(response.starts_with("HTTP/1.1 404"));
    }
    assert_eq!(task.await.unwrap(), Err(ListenerError::TooManyConnections));
    assert!(TcpStream::connect(address(&uri)).await.is_err());
}

#[tokio::test]
async fn loopback_timeout_and_cancel_are_reported() {
    let listener = LoopbackListener::bind().await.unwrap();
    assert_eq!(
        listener
            .wait(Duration::from_millis(1), &CancellationToken::new(), &|_| {
                true
            })
            .await,
        Err(ListenerError::Timeout)
    );
    let listener = LoopbackListener::bind().await.unwrap();
    let token = CancellationToken::new();
    let cancel = token.clone();
    let task = tokio::spawn(async move {
        listener
            .wait(Duration::from_secs(2), &cancel, &|_| true)
            .await
    });
    token.cancel();
    assert_eq!(task.await.unwrap(), Err(ListenerError::Cancelled));
}

#[tokio::test]
async fn loopback_closes_after_the_first_valid_redirect() {
    let listener = LoopbackListener::bind().await.unwrap();
    let uri = listener.redirect_uri();
    let host = address(&uri);
    let task = tokio::spawn(async move {
        listener
            .wait(Duration::from_secs(2), &CancellationToken::new(), &|_| true)
            .await
    });
    let _ = request(&uri, "/callback?state=done", &host).await;
    assert_eq!(task.await.unwrap().unwrap(), "state=done");
    assert!(TcpStream::connect(address(&uri)).await.is_err());
}

#[test]
fn accepted_content_length_matches_body() {
    let text = std::str::from_utf8(ACCEPTED).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let content_length = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap();
    assert_eq!(content_length, body.len());
}
