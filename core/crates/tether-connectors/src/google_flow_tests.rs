use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::google::{
    DriveKind, GoogleClient, GoogleClock, GoogleError, GoogleFuture, GoogleHttp, GoogleRequest,
    GoogleResponse, GoogleSleeper, SleepFuture,
};

struct FakeHttp {
    replies: Mutex<VecDeque<Result<GoogleResponse, GoogleError>>>,
    requests: Mutex<Vec<GoogleRequest>>,
}

impl FakeHttp {
    fn scripted(replies: Vec<Result<GoogleResponse, GoogleError>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().collect()),
            requests: Mutex::new(Vec::new()),
        })
    }
}

impl GoogleHttp for FakeHttp {
    fn request(&self, request: GoogleRequest) -> GoogleFuture<'_> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(request);
        let reply = self
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
            .unwrap_or(Err(GoogleError::Offline));
        Box::pin(std::future::ready(reply))
    }
}

struct ZeroClock;

impl GoogleClock for ZeroClock {
    fn now(&self) -> u64 {
        0
    }
}

struct ReadySleeper;

impl GoogleSleeper for ReadySleeper {
    fn sleep(&self, _duration: Duration) -> SleepFuture<'_> {
        Box::pin(std::future::ready(()))
    }
}

#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
fn response(status: u16, body: serde_json::Value) -> Result<GoogleResponse, GoogleError> {
    Ok(GoogleResponse {
        status,
        body: serde_json::to_vec(&body).unwrap_or_default(),
        retry_after_seconds: None,
    })
}

fn token() -> Result<GoogleResponse, GoogleError> {
    response(
        200,
        json!({"access_token": "fake-access-token", "expires_in": 3_600}),
    )
}

fn make_client(replies: Vec<Result<GoogleResponse, GoogleError>>) -> (GoogleClient, Arc<FakeHttp>) {
    let http = FakeHttp::scripted(replies);
    let client = GoogleClient::with_http_for_test(
        "fake-client-id",
        "fake-client-secret",
        Arc::clone(&http) as Arc<dyn GoogleHttp>,
        Arc::new(ZeroClock),
        Arc::new(ReadySleeper),
    )
    .unwrap_or_else(|error| panic!("fake client should build: {error}"));
    client.set_refresh_token("fake-refresh-token".into());
    (client, http)
}

fn requests(http: &FakeHttp) -> Vec<GoogleRequest> {
    http.requests
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn drive_file(mime_type: &str, size: u64) -> serde_json::Value {
    json!({"id": "file_id", "name": "note", "mimeType": mime_type, "size": size, "modifiedTime": "2026-12-06T00:00:00Z"})
}

#[tokio::test]
async fn request_shapes_escape_filters_ranges_and_keep_bearer_only_in_auth() {
    let (client, http) = make_client(vec![token(), response(200, json!({"files": []}))]);
    client
        .drive_list(Some("O'Reilly\\notes"), 500, &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("list should work: {error}"));
    let request = &requests(&http)[1];
    assert_eq!(request.method, "GET");
    assert!(request.url.contains("&pageSize=50&"));
    assert!(request.url.contains("O%5C%27Reilly%5C%5Cnotes"));
    assert_eq!(request.bearer.as_deref(), Some("fake-access-token"));
    assert_eq!(request.headers.len(), 0);
    assert!(request.body.is_none());

    let (client, http) = make_client(vec![token(), response(200, json!({"values": [["one"]]}))]);
    client
        .sheets_read("file_id", "Sheet 1!A1:B2", &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("sheet read should work: {error}"));
    let request = &requests(&http)[1];
    assert_eq!(request.method, "GET");
    assert!(request.url.contains("Sheet%201%21A1%3AB2"));
    assert_eq!(request.bearer.as_deref(), Some("fake-access-token"));

    let (client, http) = make_client(vec![token(), response(200, json!({}))]);
    client
        .sheets_write(
            "file_id",
            "Sheet 1!A1",
            vec![vec!["value".into()]],
            true,
            &CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|error| panic!("sheet write should work: {error}"));
    let request = &requests(&http)[1];
    assert_eq!(request.method, "POST");
    assert!(request.url.contains(":append?valueInputOption=RAW"));
    assert_eq!(request.content_type.as_deref(), Some("application/json"));
    assert!(String::from_utf8_lossy(request.body.as_deref().unwrap_or_default()).contains("value"));
}

#[tokio::test]
async fn sheet_write_sends_formula_like_text_unchanged_under_raw() {
    let (client, http) = make_client(vec![token(), response(200, json!({}))]);

    client
        .sheets_write(
            "file_id",
            "A1",
            vec![vec!["=1+1".into()]],
            false,
            &CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|error| panic!("sheet write should work: {error}"));

    let request = &requests(&http)[1];
    assert!(request.url.contains("?valueInputOption=RAW"));
    assert!(String::from_utf8_lossy(request.body.as_deref().unwrap_or_default()).contains("=1+1"));
}

#[tokio::test]
async fn drive_read_uses_metadata_and_media_endpoint_shapes() {
    let (client, http) = make_client(vec![
        token(),
        response(200, drive_file("text/plain", 4)),
        response(200, json!("plain text")),
    ]);
    assert_eq!(
        client
            .drive_read("file_id", &CancellationToken::new())
            .await
            .unwrap_or_default(),
        "\"plain text\""
    );
    let recorded = requests(&http);
    assert_eq!(
        recorded[1].url,
        "https://www.googleapis.com/drive/v3/files/file_id"
    );
    assert_eq!(
        recorded[2].url,
        "https://www.googleapis.com/drive/v3/files/file_id?alt=media"
    );
}

#[tokio::test]
async fn drive_create_uses_the_upload_endpoint_and_media_type() {
    let (client, http) = make_client(vec![token(), response(200, json!({"id": "created"}))]);
    client
        .drive_create(
            "notes.txt",
            DriveKind::Text,
            "body",
            &CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|error| panic!("text create should work: {error}"));
    let request = &requests(&http)[1];
    assert_eq!(request.method, "POST");
    assert!(
        request
            .url
            .ends_with("/upload/drive/v3/files?uploadType=multipart")
    );
    assert!(
        String::from_utf8_lossy(request.body.as_deref().unwrap_or_default()).contains("text/plain")
    );
}

#[tokio::test]
async fn drive_update_uses_patch_and_the_file_id_path() {
    let (client, http) = make_client(vec![
        token(),
        response(200, drive_file("application/vnd.google-apps.document", 4)),
        response(200, json!({"id": "file_id"})),
    ]);
    client
        .drive_update("file_id", "updated", &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("update should work: {error}"));
    assert_eq!(requests(&http)[2].method, "PATCH");
    assert!(
        requests(&http)[2]
            .url
            .contains("/upload/drive/v3/files/file_id?uploadType=multipart")
    );
}

#[tokio::test]
async fn ids_and_ranges_are_refused_before_any_request() {
    let (client, http) = make_client(Vec::new());
    for id in ["", "a/b", "..", "a?b", &"x".repeat(101)] {
        assert!(matches!(
            client.drive_get(id, &CancellationToken::new()).await,
            Err(GoogleError::BadId)
        ));
    }
    for range in ["A1/B2", "A1?B2", &"A".repeat(101)] {
        assert!(matches!(
            client
                .sheets_read("file_id", range, &CancellationToken::new())
                .await,
            Err(GoogleError::BadRange)
        ));
    }
    assert!(requests(&http).is_empty());
}

#[tokio::test]
async fn read_and_write_limits_are_checked_before_download_or_upload() {
    let (client, http) = make_client(Vec::new());
    assert_eq!(
        client
            .drive_create(
                "large",
                DriveKind::Text,
                &"x".repeat(5 * 1024 * 1024 + 1),
                &CancellationToken::new()
            )
            .await,
        Err(GoogleError::TooLarge)
    );
    assert!(requests(&http).is_empty());
}

#[tokio::test]
async fn drive_read_refuses_a_file_over_ten_megabytes() {
    let (client, http) = make_client(vec![
        token(),
        response(200, drive_file("text/plain", 10 * 1024 * 1024 + 1)),
    ]);
    assert_eq!(
        client
            .drive_read("file_id", &CancellationToken::new())
            .await,
        Err(GoogleError::TooLarge)
    );
    assert_eq!(requests(&http).len(), 2);
}

#[tokio::test]
async fn updates_and_sheet_writes_refuse_content_over_five_megabytes() {
    let (client, http) = make_client(Vec::new());
    assert_eq!(
        client
            .drive_update(
                "file_id",
                &"x".repeat(5 * 1024 * 1024 + 1),
                &CancellationToken::new()
            )
            .await,
        Err(GoogleError::TooLarge)
    );
    assert_eq!(requests(&http).len(), 0);

    let (client, http) = make_client(Vec::new());
    let large_rows = vec![vec!["x".repeat(5 * 1024 * 1024)]];
    assert_eq!(
        client
            .sheets_write(
                "file_id",
                "A1",
                large_rows,
                false,
                &CancellationToken::new()
            )
            .await,
        Err(GoogleError::TooLarge)
    );
    assert_eq!(requests(&http).len(), 0);

    let (client, http) = make_client(vec![
        token(),
        response(200, drive_file("application/octet-stream", 12)),
    ]);
    assert!(matches!(
        client
            .drive_read("file_id", &CancellationToken::new())
            .await,
        Err(GoogleError::Protocol(_))
    ));
    assert_eq!(requests(&http).len(), 2);
}

#[tokio::test]
async fn sheet_read_cuts_after_five_thousand_cells_and_reports_it() {
    let values: Vec<Vec<String>> = (0..5_001).map(|index| vec![index.to_string()]).collect();
    let (client, _http) = make_client(vec![token(), response(200, json!({"values": values}))]);

    let result = client
        .sheets_read("file_id", "A:A", &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("sheet read should work: {error}"));
    assert!(result.cut);
    assert_eq!(result.rows.len(), 5_000);
    assert_eq!(result.rows[4_999][0], "4999");
}

#[tokio::test]
async fn doc_upload_uses_markdown_then_escaped_html_after_a_client_error() {
    let (client, http) = make_client(vec![
        token(),
        response(400, json!({"error": "bad"})),
        response(200, json!({"id": "created"})),
    ]);

    let result = client
        .drive_create(
            "Report",
            DriveKind::Doc,
            "a < b & c",
            &CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|error| panic!("doc create should work: {error}"));
    assert!(result.used_html_fallback);
    let recorded = requests(&http);
    assert_eq!(recorded.len(), 3);
    assert_eq!(recorded[1].method, "POST");
    assert_eq!(recorded[2].method, "POST");
    let first = String::from_utf8_lossy(recorded[1].body.as_deref().unwrap_or_default());
    let second = String::from_utf8_lossy(recorded[2].body.as_deref().unwrap_or_default());
    assert!(first.contains("application/vnd.google-apps.document"));
    assert!(first.contains("text/markdown"));
    assert!(second.contains("text/html"));
    assert!(second.contains("&lt;"));
    assert!(second.contains("&amp;"));
}

#[tokio::test]
async fn doc_upload_does_not_retry_a_server_error() {
    let (client, http) = make_client(vec![token(), response(500, json!({}))]);

    assert_eq!(
        client
            .drive_create("Report", DriveKind::Doc, "body", &CancellationToken::new())
            .await,
        Err(GoogleError::Offline)
    );
    assert_eq!(requests(&http).len(), 2);
}

#[tokio::test]
async fn doc_upload_does_not_retry_rate_limit_or_not_found_errors() {
    let cases = [
        (
            429,
            json!({}),
            GoogleError::RateLimited {
                retry_after_ms: 1_000,
            },
        ),
        (404, json!({}), GoogleError::NotFound),
        (
            403,
            json!({"error": {"errors": [{"reason": "rateLimitExceeded"}]}}),
            GoogleError::RateLimited {
                retry_after_ms: 1_000,
            },
        ),
    ];

    for (status, body, expected) in cases {
        let (client, http) = make_client(vec![token(), response(status, body)]);

        assert_eq!(
            client
                .drive_create("Report", DriveKind::Doc, "body", &CancellationToken::new())
                .await,
            Err(expected)
        );
        assert_eq!(requests(&http).len(), 2);
    }
}

#[tokio::test]
async fn status_mapping_handles_rate_limits_not_found_offline_and_transport() {
    let mut rate =
        response(429, json!({})).unwrap_or_else(|error| panic!("response should build: {error}"));
    rate.retry_after_seconds = Some(7);
    let cases = vec![
        (
            vec![token(), Ok(rate)],
            GoogleError::RateLimited {
                retry_after_ms: 7_000,
            },
        ),
        (
            vec![
                token(),
                response(
                    403,
                    json!({"error": {"errors": [{"reason": "rateLimitExceeded"}]}}),
                ),
            ],
            GoogleError::RateLimited {
                retry_after_ms: 1_000,
            },
        ),
        (
            vec![token(), response(404, json!({}))],
            GoogleError::NotFound,
        ),
        (
            vec![token(), response(500, json!({}))],
            GoogleError::Offline,
        ),
        (
            vec![token(), Err(GoogleError::Offline)],
            GoogleError::Offline,
        ),
    ];
    for (replies, expected) in cases {
        let (client, _http) = make_client(replies);
        assert_eq!(
            client.drive_get("file_id", &CancellationToken::new()).await,
            Err(expected)
        );
    }
}

#[tokio::test]
async fn revoke_posts_refresh_token_and_clears_state_on_success_or_failure() {
    let (client, http) = make_client(vec![response(200, json!({}))]);
    assert!(client.revoke(&CancellationToken::new()).await);
    let request = &requests(&http)[0];
    assert_eq!(request.url, "https://oauth2.googleapis.com/revoke");
    assert_eq!(request.method, "POST");
    assert!(request.bearer.is_none());
    assert!(
        String::from_utf8_lossy(request.body.as_deref().unwrap_or_default())
            .contains("token=fake-refresh-token")
    );
    assert_eq!(
        client.access_token(&CancellationToken::new()).await,
        Err(GoogleError::NotSignedIn)
    );

    let (client, _http) = make_client(vec![Err(GoogleError::Offline)]);
    assert!(!client.revoke(&CancellationToken::new()).await);
    assert_eq!(
        client.access_token(&CancellationToken::new()).await,
        Err(GoogleError::NotSignedIn)
    );
}
