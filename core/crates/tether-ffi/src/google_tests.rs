use std::collections::VecDeque;
use std::future::pending;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use tether_connectors::{GoogleError, GoogleFuture, GoogleHttp, GoogleRequest, GoogleResponse};

use super::{GoogleAccountView, GoogleRuntime, GoogleRuntimeError, SecretVault, SecretsPlatform};

const CLIENT_ID: &str = "fake-client-id";
const CLIENT_SECRET: &str = "fake-client-secret";
const REFRESH_TOKEN: &str = "fake-refresh-token";
const DEVICE_CODE: &str = "fake-device-code";
const USER_CODE: &str = "fake-user-code";

#[derive(Clone)]
enum Reply {
    Response(u16, serde_json::Value),
    Error(GoogleError),
    Pending,
}

struct FakeHttp {
    replies: Mutex<VecDeque<Reply>>,
    requests: AtomicUsize,
}

impl FakeHttp {
    fn new(replies: impl IntoIterator<Item = Reply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().collect()),
            requests: AtomicUsize::new(0),
        })
    }

    fn request_count(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

impl GoogleHttp for FakeHttp {
    fn request(&self, _request: GoogleRequest) -> GoogleFuture<'_> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        let reply = self
            .replies
            .lock()
            .expect("fake HTTP lock")
            .pop_front()
            .unwrap_or(Reply::Error(GoogleError::Offline));
        match reply {
            Reply::Response(status, body) => Box::pin(std::future::ready(Ok(GoogleResponse {
                status,
                body: serde_json::to_vec(&body).expect("response JSON"),
                retry_after_seconds: None,
            }))),
            Reply::Error(error) => Box::pin(std::future::ready(Err(error))),
            Reply::Pending => Box::pin(pending()),
        }
    }
}

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, super::SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, super::SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

fn vault() -> (tempfile::TempDir, Arc<SecretVault>) {
    let dir = tempfile::tempdir().expect("test directory");
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    (dir, vault)
}

fn device_reply() -> Reply {
    Reply::Response(
        200,
        json!({
            "device_code": DEVICE_CODE,
            "user_code": USER_CODE,
            "verification_url": "https://google.example/device",
            "expires_in": 600,
            "interval": 5
        }),
    )
}

fn success_replies(email: Option<&str>) -> Vec<Reply> {
    let userinfo = email.map_or_else(
        || Reply::Response(404, json!({})),
        |email| Reply::Response(200, json!({"email": email})),
    );
    vec![
        device_reply(),
        Reply::Response(
            200,
            json!({"access_token": "fake-access-token", "refresh_token": REFRESH_TOKEN, "expires_in": 3600}),
        ),
        userinfo,
    ]
}

fn runtime(replies: impl IntoIterator<Item = Reply>) -> (tempfile::TempDir, Arc<GoogleRuntime>) {
    let (dir, runtime, _http) = runtime_with_http(replies);
    (dir, runtime)
}

fn runtime_with_http(
    replies: impl IntoIterator<Item = Reply>,
) -> (tempfile::TempDir, Arc<GoogleRuntime>, Arc<FakeHttp>) {
    let (dir, vault) = vault();
    let http = FakeHttp::new(replies);
    let client = tether_connectors::GoogleClient::with_http(
        CLIENT_ID,
        CLIENT_SECRET,
        Arc::clone(&http) as Arc<dyn GoogleHttp>,
    )
    .expect("fake client");
    (
        dir,
        GoogleRuntime::with_client_for_test(vault, Some(client)),
        http,
    )
}

#[test]
fn availability_follows_client_configuration() {
    let (_dir, vault) = vault();
    let empty_id = GoogleRuntime::new(vault.clone(), String::new(), CLIENT_SECRET.into());
    let empty_secret = GoogleRuntime::new(vault.clone(), CLIENT_ID.into(), String::new());
    let ready = GoogleRuntime::new(vault, CLIENT_ID.into(), CLIENT_SECRET.into());

    assert!(!empty_id.available());
    assert!(!empty_secret.available());
    assert!(ready.available());
    assert_eq!(
        empty_id.start_sign_in(),
        Err(GoogleRuntimeError::NotAvailable)
    );
    assert_eq!(
        empty_id.complete_sign_in(),
        Err(GoogleRuntimeError::NotAvailable)
    );
}

#[test]
fn status_tracks_email_and_disconnect() {
    let (_dir, runtime) = runtime(success_replies(Some("person@example.com")));
    assert!(!runtime.status().signed_in);
    assert_eq!(runtime.status().account, None);

    runtime.start_sign_in().expect("device code");
    let account = runtime.complete_sign_in().expect("sign in");
    assert_eq!(
        account,
        GoogleAccountView {
            account: Some("person@example.com".into())
        }
    );
    assert_eq!(
        runtime.status().account.as_deref(),
        Some("person@example.com")
    );
    assert!(runtime.status().signed_in);

    let (_dir, disconnected, _vault) = runtime_with_token(vec![Reply::Response(200, json!({}))]);
    assert!(disconnected.disconnect());
    assert!(!disconnected.status().signed_in);
    assert_eq!(disconnected.status().account, None);
}

#[test]
fn status_allows_a_signed_in_account_without_email() {
    let (_dir, runtime) = runtime(success_replies(None));
    runtime.start_sign_in().expect("device code");

    assert_eq!(runtime.complete_sign_in().expect("sign in").account, None);
    assert_eq!(runtime.status().account, None);
    assert!(runtime.status().signed_in);
}

#[test]
fn start_sign_in_exposes_no_device_code_or_secret() {
    let (_dir, runtime) = runtime(vec![device_reply()]);
    let view = runtime.start_sign_in().expect("device code");
    let debug = format!("{view:?}");

    assert_eq!(view.user_code, USER_CODE);
    assert!(!debug.contains(DEVICE_CODE));
    assert!(!debug.contains(CLIENT_SECRET));
    assert!(!format!("{view:?}").contains(REFRESH_TOKEN));
    for error in [
        GoogleRuntimeError::NotAvailable,
        GoogleRuntimeError::NotSignedIn,
        GoogleRuntimeError::SignInDenied,
        GoogleRuntimeError::SignInExpired,
        GoogleRuntimeError::Cancelled,
        GoogleRuntimeError::NoNetwork,
        GoogleRuntimeError::RateLimited,
        GoogleRuntimeError::Other,
    ] {
        let text = format!("{error:?} {error}");
        assert!(!text.contains(CLIENT_ID));
        assert!(!text.contains(CLIENT_SECRET));
        assert!(!text.contains(REFRESH_TOKEN));
        assert!(!text.contains(DEVICE_CODE));
    }
}

#[test]
fn sign_in_writes_refresh_and_account_only_after_success() {
    let (_dir, runtime) = runtime(success_replies(Some("person@example.com")));
    runtime.start_sign_in().expect("device code");
    runtime.complete_sign_in().expect("sign in");

    assert!(runtime.status().signed_in);
    assert_eq!(
        runtime.status().account.as_deref(),
        Some("person@example.com")
    );
}

#[test]
fn denied_expired_and_failed_poll_leave_vault_empty() {
    let cases = [
        (
            Reply::Response(400, json!({"error": "access_denied"})),
            GoogleRuntimeError::SignInDenied,
        ),
        (
            Reply::Response(400, json!({"error": "expired_token"})),
            GoogleRuntimeError::SignInExpired,
        ),
        (
            Reply::Error(GoogleError::Offline),
            GoogleRuntimeError::NoNetwork,
        ),
    ];
    for (poll_reply, expected) in cases {
        let (_dir, runtime) = runtime(vec![device_reply(), poll_reply]);
        runtime.start_sign_in().expect("device code");

        assert_eq!(runtime.complete_sign_in(), Err(expected));
        assert!(!runtime.status().signed_in);
        assert_eq!(runtime.status().account, None);
    }
}

#[test]
fn cancel_sign_in_ends_a_blocked_completion() {
    let (_dir, runtime) = runtime(vec![device_reply(), Reply::Pending]);
    runtime.start_sign_in().expect("device code");
    let worker = Arc::clone(&runtime);
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        sender
            .send(worker.complete_sign_in())
            .expect("completion result");
    });
    runtime.cancel_sign_in();

    assert_eq!(
        receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("cancel timeout"),
        Err(GoogleRuntimeError::Cancelled)
    );
}

#[test]
fn starting_again_cancels_the_first_completion() {
    let (_dir, runtime, http) =
        runtime_with_http(vec![device_reply(), Reply::Pending, device_reply()]);
    runtime.start_sign_in().expect("first device code");
    let worker = Arc::clone(&runtime);
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        sender
            .send(worker.complete_sign_in())
            .expect("completion result");
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while http.request_count() < 2 && Instant::now() < deadline {
        thread::yield_now();
    }
    assert_eq!(http.request_count(), 2);

    runtime.start_sign_in().expect("second device code");

    assert_eq!(
        receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("second sign in timeout"),
        Err(GoogleRuntimeError::Cancelled)
    );
}

#[test]
fn disconnect_deletes_both_keys_after_success_or_failure() {
    for reply in [
        Reply::Response(200, json!({})),
        Reply::Error(GoogleError::Offline),
    ] {
        let expected = matches!(reply, Reply::Response(..));
        let (_dir, runtime, vault) = runtime_with_token(vec![reply]);
        assert_eq!(runtime.disconnect(), expected);
        assert!(!runtime.status().signed_in);
        assert_eq!(runtime.status().account, None);
        assert!(!vault.has("connector-google-refresh").unwrap());
        assert!(!vault.has("connector-google-account").unwrap());
    }
}

#[test]
fn disconnect_without_a_token_does_not_call_google() {
    let (_dir, runtime) = runtime(Vec::new());

    assert!(runtime.disconnect());
    assert!(!runtime.status().signed_in);
}

#[test]
fn session_registers_google_tools_only_with_configuration_and_refresh_token() {
    let _config_lock = super::google::google_config_test_lock();
    let (_dir, vault) = vault();
    vault
        .put("connector-google-refresh", REFRESH_TOKEN)
        .expect("refresh token");
    super::configure_google(CLIENT_ID.into(), CLIENT_SECRET.into());

    let handler = super::google::google_handler(&vault).expect("Google handler");
    assert_eq!(
        handler
            .specs()
            .into_iter()
            .map(|spec| spec.name)
            .collect::<Vec<_>>(),
        [
            "drive_list",
            "drive_read",
            "drive_create",
            "drive_update",
            "sheets_read",
            "sheets_write"
        ]
    );
    super::configure_google(String::new(), String::new());
}

#[test]
fn session_omits_google_tools_without_pair_token_or_readable_vault() {
    let _config_lock = super::google::google_config_test_lock();
    let (dir, configured_vault) = vault();
    configured_vault
        .put("connector-google-refresh", REFRESH_TOKEN)
        .expect("refresh token");

    super::configure_google(String::new(), String::new());
    assert!(super::google::google_handler(&configured_vault).is_none());
    assert_eq!(super::google::google_config(), None);
    super::configure_google(CLIENT_ID.into(), String::new());
    assert!(super::google::google_handler(&configured_vault).is_none());
    assert_eq!(super::google::google_config(), None);
    super::configure_google(String::new(), CLIENT_SECRET.into());
    assert_eq!(super::google::google_config(), None);

    super::configure_google(CLIENT_ID.into(), CLIENT_SECRET.into());
    let (_empty_dir, empty_vault) = vault();
    assert!(super::google::google_handler(&empty_vault).is_none());

    let broken = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(FailingPlatform),
    );
    assert!(super::google::google_handler(&broken).is_none());
    super::configure_google(String::new(), String::new());
}

fn runtime_with_token(
    replies: impl IntoIterator<Item = Reply>,
) -> (tempfile::TempDir, Arc<GoogleRuntime>, Arc<SecretVault>) {
    let (dir, vault) = vault();
    vault
        .put("connector-google-refresh", REFRESH_TOKEN)
        .expect("refresh token");
    vault
        .put("connector-google-account", "person@example.com")
        .expect("account");
    let client = tether_connectors::GoogleClient::with_http(
        CLIENT_ID,
        CLIENT_SECRET,
        FakeHttp::new(replies),
    )
    .expect("fake client");
    client.set_refresh_token(REFRESH_TOKEN.into());
    (
        dir,
        GoogleRuntime::with_client_for_test(Arc::clone(&vault), Some(client)),
        vault,
    )
}

struct FailingPlatform;

impl SecretsPlatform for FailingPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, super::SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        _wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, super::SecretsPlatformFailure> {
        Err(super::SecretsPlatformFailure::Failed {
            detail: "test vault failure".into(),
        })
    }
}

#[test]
fn a_second_sign_in_without_an_email_clears_the_first_email() {
    let mut replies = success_replies(Some("person@example.com"));
    replies.extend(success_replies(None));
    let (_dir, runtime) = runtime(replies);
    runtime.start_sign_in().expect("first device code");
    runtime.complete_sign_in().expect("first sign in");
    runtime.start_sign_in().expect("second device code");

    assert_eq!(
        runtime.complete_sign_in().expect("second sign in").account,
        None
    );
    assert!(runtime.status().signed_in);
    assert_eq!(runtime.status().account, None);
}
