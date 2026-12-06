use std::collections::VecDeque;
use std::future::pending;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::google::{
    DeviceCode, GoogleClient, GoogleClock, GoogleError, GoogleFuture, GoogleHttp, GoogleRequest,
    GoogleResponse, GoogleSleeper, ReqwestGoogleHttp, SleepFuture, google_protocol::parse_values,
    google_protocol::upload_parts, validate_google_url,
};

#[derive(Clone)]
struct FakeHttp {
    replies: Arc<Mutex<VecDeque<Result<GoogleResponse, GoogleError>>>>,
    requests: Arc<Mutex<Vec<GoogleRequest>>>,
}

impl FakeHttp {
    fn scripted(replies: Vec<Result<GoogleResponse, GoogleError>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Arc::new(Mutex::new(replies.into_iter().collect())),
            requests: Arc::new(Mutex::new(Vec::new())),
        })
    }

    fn requests(&self) -> Vec<GoogleRequest> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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
        Box::pin(async move {
            tokio::task::yield_now().await;
            reply
        })
    }
}

struct FakeClock {
    seconds: AtomicU64,
}

impl FakeClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            seconds: AtomicU64::new(0),
        })
    }

    fn set(&self, seconds: u64) {
        self.seconds.store(seconds, Ordering::Relaxed);
    }
}

impl GoogleClock for FakeClock {
    fn now(&self) -> u64 {
        self.seconds.load(Ordering::Relaxed)
    }
}

struct FakeSleeper {
    clock: Arc<FakeClock>,
    sleeps: Arc<Mutex<Vec<Duration>>>,
    pending: AtomicBool,
}

impl FakeSleeper {
    fn new(clock: Arc<FakeClock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            sleeps: Arc::new(Mutex::new(Vec::new())),
            pending: AtomicBool::new(false),
        })
    }

    fn set_pending(&self, pending: bool) {
        self.pending.store(pending, Ordering::Relaxed);
    }

    fn sleeps(&self) -> Vec<Duration> {
        self.sleeps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl GoogleSleeper for FakeSleeper {
    fn sleep(&self, duration: Duration) -> SleepFuture<'_> {
        self.sleeps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(duration);
        let clock = Arc::clone(&self.clock);
        let should_wait = self.pending.load(Ordering::Relaxed);
        Box::pin(apply_sleep(clock, duration, should_wait))
    }
}

async fn apply_sleep(clock: Arc<FakeClock>, duration: Duration, should_wait: bool) {
    if should_wait {
        pending::<()>().await;
    }
    clock
        .seconds
        .fetch_add(duration.as_secs(), Ordering::Relaxed);
}

async fn poll_with_cancel(
    client: GoogleClient,
    code: DeviceCode,
    cancel: CancellationToken,
) -> Result<super::google::SignIn, GoogleError> {
    client.poll_device_flow(&code, &cancel).await
}

async fn wait_for_first_sleep(sleeper: &FakeSleeper) {
    while sleeper.sleeps().is_empty() {
        tokio::task::yield_now().await;
    }
}

fn flow_error(name: &str) -> GoogleError {
    match name {
        "access_denied" => GoogleError::SignInDenied,
        _ => GoogleError::SignInExpired,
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

fn client(
    replies: Vec<Result<GoogleResponse, GoogleError>>,
) -> (
    GoogleClient,
    Arc<FakeHttp>,
    Arc<FakeClock>,
    Arc<FakeSleeper>,
) {
    let http = FakeHttp::scripted(replies);
    let clock = FakeClock::new();
    let sleeper = FakeSleeper::new(Arc::clone(&clock));
    let client = GoogleClient::with_http_for_test(
        "fake-client-id",
        "fake-client-secret",
        Arc::clone(&http) as Arc<dyn GoogleHttp>,
        Arc::clone(&clock) as Arc<dyn GoogleClock>,
        Arc::clone(&sleeper) as Arc<dyn GoogleSleeper>,
    )
    .unwrap_or_else(|error| panic!("fake client should build: {error}"));
    (client, http, clock, sleeper)
}

fn token_reply(
    access_token: &str,
    refresh_token: Option<&str>,
    expires_in: u64,
) -> Result<GoogleResponse, GoogleError> {
    response(
        200,
        json!({
            "access_token": access_token,
            "expires_in": expires_in,
            "refresh_token": refresh_token
        }),
    )
}

#[test]
fn missing_sheet_values_means_no_rows_without_cutting() {
    assert_eq!(parse_values(br"{}", 5), Ok((Vec::new(), false)));
}

#[test]
fn non_array_sheet_values_remains_a_protocol_error() {
    assert!(matches!(
        parse_values(br#"{"values": {}}"#, 5),
        Err(GoogleError::Protocol(_))
    ));
}

#[test]
fn multipart_body_does_not_treat_content_boundaries_as_form_boundaries() {
    let content = "old --tether-google-boundary\r\n--tether-google-boundary--\r\n";
    let (body, content_type) = upload_parts(
        "tether-google-boundary-0",
        "text/plain",
        format!("tether-google-boundary-0 {content}").as_bytes(),
    );
    let boundary = content_type
        .strip_prefix("multipart/related; boundary=")
        .unwrap_or_default();
    let delimiter = format!("\r\n--{boundary}");

    assert_eq!(boundary, "tether-google-boundary-1");
    assert_eq!(
        String::from_utf8_lossy(&body).matches(&delimiter).count(),
        2
    );
}

#[test]
fn new_refuses_empty_client_credentials() {
    assert!(matches!(
        GoogleClient::new("", "fake-client-secret"),
        Err(GoogleError::NotAvailable)
    ));
    assert!(matches!(
        GoogleClient::new("fake-client-id", ""),
        Err(GoogleError::NotAvailable)
    ));
}

#[test]
fn debug_text_hides_credentials_and_tokens() {
    let client = GoogleClient::new("fake-client-id", "fake-client-secret");
    let error = GoogleError::Protocol("fixed protocol message".into());

    assert!(!format!("{client:?}").contains("fake-client-id"));
    assert!(!format!("{client:?}").contains("fake-client-secret"));
    assert!(!error.to_string().contains("fake-refresh-token"));
}

#[tokio::test]
async fn debug_text_hides_device_and_sign_in_tokens() {
    let (client, _http, _clock, _sleeper) = client(vec![
        response(
            200,
            json!({"device_code": "fake-device-code", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 2}),
        ),
        token_reply("fake-access-token", Some("fake-refresh-token"), 3_600),
        response(200, json!({"email": "person@example.test"})),
    ]);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("device flow should start: {error}"));
    let sign_in = client
        .poll_device_flow(&code, &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("device flow should finish: {error}"));

    assert!(!format!("{code:?}").contains("fake-device-code"));
    assert!(!format!("{sign_in:?}").contains("fake-refresh-token"));
    assert!(!format!("{sign_in:?}").contains("fake-access-token"));
}

#[test]
fn allowed_google_hosts_pass_the_shared_url_check() {
    for host in [
        "accounts.google.com",
        "oauth2.googleapis.com",
        "openidconnect.googleapis.com",
        "www.googleapis.com",
        "sheets.googleapis.com",
    ] {
        assert!(
            validate_google_url(&format!("https://{host}/v1")).is_ok(),
            "{host}"
        );
    }
}

#[test]
fn unsafe_google_urls_are_rejected_before_transport() {
    for url in [
        "https://evil.example/v1",
        "https://www.googleapis.com.evil.example/v1",
        "http://www.googleapis.com/v1",
        "https://user:password@www.googleapis.com/v1",
        "https://evil.example/redirect-target",
    ] {
        assert!(
            matches!(validate_google_url(url), Err(GoogleError::Protocol(_))),
            "{url}"
        );
    }
}

#[tokio::test]
async fn real_transport_rejects_unsafe_url_without_sending() {
    let transport =
        ReqwestGoogleHttp::new().unwrap_or_else(|error| panic!("transport should build: {error}"));
    let result = transport
        .request(GoogleRequest {
            method: "GET".into(),
            url: "https://evil.example/v1".into(),
            bearer: Some("fake-token".into()),
            headers: Vec::new(),
            body: None,
            content_type: None,
            timeout: Duration::from_secs(1),
        })
        .await;

    assert!(matches!(result, Err(GoogleError::Protocol(_))));
}

#[tokio::test]
async fn device_flow_waits_pending_respects_minimum_and_reads_email() {
    let (client, http, _clock, sleeper) = client(vec![
        response(
            200,
            json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 2}),
        ),
        response(400, json!({"error": "authorization_pending"})),
        response(400, json!({"error": "authorization_pending"})),
        token_reply("access", Some("refresh"), 3_600),
        response(200, json!({"email": "person@example.test"})),
    ]);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("start should work: {error}"));
    let sign_in = client
        .poll_device_flow(&code, &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("poll should work: {error}"));

    assert_eq!(code.interval, 5);
    assert_eq!(sign_in.email.as_deref(), Some("person@example.test"));
    assert_eq!(
        sleeper.sleeps(),
        vec![Duration::from_secs(5), Duration::from_secs(5)]
    );
    assert_eq!(http.requests().len(), 5);
}

#[tokio::test]
async fn device_flow_slow_down_adds_five_seconds_to_waits() {
    let (client, _http, _clock, sleeper) = client(vec![
        response(
            200,
            json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 5}),
        ),
        response(400, json!({"error": "slow_down"})),
        token_reply("access", Some("refresh"), 3_600),
        response(500, json!({})),
    ]);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("start should work: {error}"));
    let sign_in = client
        .poll_device_flow(&code, &CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("poll should work: {error}"));

    assert_eq!(sign_in.email, None);
    assert_eq!(sleeper.sleeps(), vec![Duration::from_secs(10)]);
}

#[tokio::test]
async fn device_flow_denied_and_expired_errors_end_the_flow() {
    for oauth_error in ["access_denied", "expired_token"] {
        let expected = flow_error(oauth_error);
        let (client, _http, _clock, _sleeper) = client(vec![
            response(
                200,
                json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 5}),
            ),
            response(400, json!({"error": oauth_error})),
        ]);
        let code = client
            .start_device_flow()
            .await
            .unwrap_or_else(|error| panic!("start should work: {error}"));

        assert!(matches!(
            client.poll_device_flow(&code, &CancellationToken::new()).await,
            Err(error) if error == expected
        ));
    }
}

#[tokio::test]
async fn device_flow_expires_from_the_clock_before_polling() {
    let (client, http, clock, _sleeper) = client(vec![response(
        200,
        json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 10, "interval": 5}),
    )]);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("start should work: {error}"));
    clock.set(10);

    assert!(matches!(
        client
            .poll_device_flow(&code, &CancellationToken::new())
            .await,
        Err(GoogleError::SignInExpired)
    ));
    assert_eq!(http.requests().len(), 1);
}

#[tokio::test]
async fn cancelled_device_flow_stops_during_a_wait() {
    let (client, _http, _clock, sleeper) = client(vec![
        response(
            200,
            json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 5}),
        ),
        response(400, json!({"error": "authorization_pending"})),
    ]);
    sleeper.set_pending(true);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("start should work: {error}"));
    let cancel = CancellationToken::new();
    let task = tokio::spawn(poll_with_cancel(client, code, cancel.clone()));
    tokio::time::timeout(Duration::from_secs(1), wait_for_first_sleep(&sleeper))
        .await
        .unwrap_or_else(|_| panic!("the poll should reach its wait"));
    cancel.cancel();

    let result = tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .unwrap_or_else(|error| panic!("cancel should finish: {error}"))
        .unwrap_or_else(|error| panic!("poll task should finish: {error}"));
    assert!(matches!(result, Err(GoogleError::Cancelled)));
}

#[tokio::test]
async fn failing_userinfo_does_not_fail_sign_in() {
    let (client, _http, _clock, _sleeper) = client(vec![
        response(
            200,
            json!({"device_code": "device", "user_code": "ABCD", "verification_url": "https://google.test/device", "expires_in": 120, "interval": 5}),
        ),
        token_reply("access", Some("refresh"), 3_600),
        Err(GoogleError::Offline),
    ]);
    let code = client
        .start_device_flow()
        .await
        .unwrap_or_else(|error| panic!("start should work: {error}"));

    assert_eq!(
        client
            .poll_device_flow(&code, &CancellationToken::new())
            .await
            .unwrap_or_else(|error| panic!("poll should work: {error}"))
            .email,
        None
    );
}

#[tokio::test]
async fn refresh_reuses_cached_token_until_the_sixty_second_margin() {
    let (client, http, clock, _sleeper) = client(vec![
        token_reply("access-one", None, 100),
        token_reply("access-two", None, 100),
    ]);
    client.set_refresh_token("fake-refresh-token".into());
    let cancel = CancellationToken::new();

    assert_eq!(
        client.access_token(&cancel).await.unwrap_or_default(),
        "access-one"
    );
    assert_eq!(
        client.access_token(&cancel).await.unwrap_or_default(),
        "access-one"
    );
    clock.set(40);
    assert_eq!(
        client.access_token(&cancel).await.unwrap_or_default(),
        "access-two"
    );
    assert_eq!(http.requests().len(), 2);
}

#[tokio::test]
async fn refresh_without_a_new_token_keeps_the_old_refresh_token() {
    let (client, http, _clock, _sleeper) = client(vec![token_reply("access", None, 3_600)]);
    client.set_refresh_token("old-refresh".into());

    assert_eq!(
        client
            .access_token(&CancellationToken::new())
            .await
            .unwrap_or_default(),
        "access"
    );
    assert!(
        String::from_utf8_lossy(http.requests()[0].body.as_deref().unwrap_or_default())
            .contains("refresh_token=old-refresh")
    );
}

#[tokio::test]
async fn refresh_with_a_new_token_replaces_the_old_refresh_token() {
    let (client, http, _clock, _sleeper) = client(vec![
        token_reply("access-one", Some("new-refresh"), 1),
        token_reply("access-two", None, 3_600),
    ]);
    client.set_refresh_token("old-refresh".into());
    let cancel = CancellationToken::new();

    assert_eq!(
        client.access_token(&cancel).await.unwrap_or_default(),
        "access-one"
    );
    assert_eq!(
        client.access_token(&cancel).await.unwrap_or_default(),
        "access-two"
    );
    assert!(
        String::from_utf8_lossy(http.requests()[1].body.as_deref().unwrap_or_default())
            .contains("refresh_token=new-refresh")
    );
}

#[tokio::test]
async fn invalid_grant_clears_refresh_state() {
    let (client, _http, _clock, _sleeper) = client(vec![response(
        400,
        json!({"error": "invalid_grant", "token": "fake-refresh-token"}),
    )]);
    client.set_refresh_token("fake-refresh-token".into());

    let error = client
        .access_token(&CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(error, GoogleError::InvalidCredentials);
    assert_eq!(
        client.access_token(&CancellationToken::new()).await,
        Err(GoogleError::NotSignedIn)
    );
    assert!(!error.to_string().contains("fake-refresh-token"));
}

#[tokio::test]
async fn no_refresh_token_returns_not_signed_in_without_a_request() {
    let (client, http, _clock, _sleeper) = client(Vec::new());

    assert_eq!(
        client.access_token(&CancellationToken::new()).await,
        Err(GoogleError::NotSignedIn)
    );
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn two_concurrent_refresh_callers_share_one_request() {
    let (client, http, _clock, _sleeper) = client(vec![token_reply("shared-access", None, 3_600)]);
    client.set_refresh_token("fake-refresh-token".into());
    let cancel = CancellationToken::new();
    let first = client.access_token(&cancel);
    let second = client.access_token(&cancel);
    let (first, second) = tokio::join!(first, second);

    assert_eq!(first.unwrap_or_default(), "shared-access");
    assert_eq!(second.unwrap_or_default(), "shared-access");
    assert_eq!(http.requests().len(), 1);
}

#[tokio::test]
async fn a_call_401_refreshes_once_and_retries_once() {
    let (client, http, _clock, _sleeper) = client(vec![
        token_reply("old-access", None, 3_600),
        response(401, json!({"token": "fake-access-token"})),
        token_reply("new-access", None, 3_600),
        response(
            200,
            json!({"id": "file", "name": "note", "mimeType": "text/plain", "size": 3}),
        ),
    ]);
    client.set_refresh_token("fake-refresh-token".into());

    assert_eq!(
        client
            .drive_get("file", &CancellationToken::new())
            .await
            .unwrap_or_else(|error| panic!("retry should work: {error}"))
            .id,
        "file"
    );
    assert_eq!(http.requests().len(), 4);
}

#[tokio::test]
async fn with_http_builds_a_client_on_the_given_transport_and_refuses_empty_credentials() {
    let http = FakeHttp::scripted(vec![token_reply("access-1", None, 3600)]);
    let client = GoogleClient::with_http(
        "fake-client-id",
        "fake-client-secret",
        Arc::clone(&http) as Arc<dyn GoogleHttp>,
    )
    .unwrap_or_else(|error| panic!("client should build: {error}"));
    client.set_refresh_token("fake-refresh-token".into());
    let cancel = CancellationToken::new();

    assert_eq!(
        client.access_token(&cancel).await.as_deref(),
        Ok("access-1")
    );
    assert_eq!(
        client.access_token(&cancel).await.as_deref(),
        Ok("access-1")
    );
    assert_eq!(http.requests().len(), 1);
    for (id, secret) in [("", "fake-client-secret"), ("fake-client-id", "")] {
        let refused = GoogleClient::with_http(id, secret, Arc::clone(&http) as Arc<dyn GoogleHttp>);
        assert!(matches!(refused, Err(GoogleError::NotAvailable)));
    }
}
