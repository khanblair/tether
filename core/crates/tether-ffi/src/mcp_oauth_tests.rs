use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::oauth::map_oauth;
use super::oauth_store::McpOAuthStore;
use super::update_tests::{PlainPlatform, add_http, factory, runtime};
use crate::SecretVault;
use crate::mcp_types::{McpRuntimeError, McpSignInStart};
use tether_engine::McpTransportFactory;
use tether_mcp::{
    CredentialStore, OAuthCredential, OAuthError, OAuthFuture, OAuthHttp, OAuthRequest,
    OAuthResponse, Secret, origin_for_url,
};
use tether_store::Store;

struct MockOAuthHttp {
    requests: Mutex<Vec<OAuthRequest>>,
}

impl MockOAuthHttp {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
        })
    }
}

impl OAuthHttp for MockOAuthHttp {
    fn send(&self, request: OAuthRequest) -> OAuthFuture {
        let body = if request.url.ends_with("/meta") {
            br#"{"resource":"https://example.test/mcp","authorization_servers":["https://auth.example.test"]}"#.to_vec()
        } else if request.url.ends_with("/token") {
            br#"{"access_token":"fake-access","token_type":"bearer","expires_in":600,"refresh_token":"fake-refresh"}"#.to_vec()
        } else {
            br#"{"issuer":"https://auth.example.test","authorization_endpoint":"https://auth.example.test/authorize","token_endpoint":"https://auth.example.test/token","code_challenge_methods_supported":["S256"]}"#.to_vec()
        };
        self.requests.lock().unwrap().push(request);
        Box::pin(async move {
            Ok(OAuthResponse {
                status: 200,
                headers: Vec::new(),
                body,
            })
        })
    }
}

#[test]
fn oauth_store_round_trips_in_the_real_vault_without_debug_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").display().to_string(),
        Arc::new(PlainPlatform),
    );
    let store = McpOAuthStore::new(&vault, "server-1").unwrap();
    let credential = credential(None, "fake-access");

    store.save(&credential).unwrap();
    let loaded = store.load().unwrap().unwrap();

    assert_eq!(loaded.access_token.expose_text().unwrap(), "fake-access");
    let debug = format!("{loaded:?}");
    assert!(!debug.contains("fake-access"));
    assert!(!debug.contains("fake-refresh"));
    store.clear().unwrap();
    assert!(store.load().unwrap().is_none());
}

#[test]
fn remove_mcp_server_clears_its_oauth_credential() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let store = McpOAuthStore::new(&runtime.vault, &id).unwrap();
    store.save(&credential(None, "fake-access")).unwrap();

    runtime.remove_mcp_server(&id).unwrap();

    assert!(store.load().unwrap().is_none());
}

#[test]
fn update_clears_oauth_only_when_the_origin_changes() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let store = McpOAuthStore::new(&runtime.vault, &id).unwrap();

    for (url, should_keep) in [
        ("https://example.test/other", true),
        ("https://example.test/mcp?new=1", true),
        ("https://example.test:8443/mcp", false),
    ] {
        store.save(&credential(None, "fake-access")).unwrap();
        let mut update = super::update_tests::update(&id, "docs");
        update.url = Some(url.into());
        runtime.update_mcp_server(update).unwrap();
        assert_eq!(store.load().unwrap().is_some(), should_keep, "{url}");
    }
    assert_ne!(
        origin_for_url("https://example.test/mcp"),
        origin_for_url("http://example.test/mcp")
    );
}

#[test]
fn definition_from_store_adds_bearer_only_for_http_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let http_id = add_http(&runtime, "docs");
    let store = Store::open(Path::new(&runtime.database_path)).unwrap();
    let http = store.load_mcp_server(&http_id).unwrap().unwrap();

    assert!(
        super::definition_from_store(&store, &runtime.vault, &http)
            .unwrap()
            .bearer
            .is_none()
    );
    McpOAuthStore::new(&runtime.vault, &http_id)
        .unwrap()
        .save(&credential(None, "fake-access"))
        .unwrap();
    assert!(
        super::definition_from_store(&store, &runtime.vault, &http)
            .unwrap()
            .bearer
            .is_some()
    );

    let stdio_id = runtime
        .add_stdio_mcp_server("local", "node", Vec::new(), Vec::new())
        .unwrap();
    McpOAuthStore::new(&runtime.vault, &stdio_id)
        .unwrap()
        .save(&credential(None, "fake-access"))
        .unwrap();
    let stdio = store.load_mcp_server(&stdio_id).unwrap().unwrap();
    assert!(
        super::definition_from_store(&store, &runtime.vault, &stdio)
            .unwrap()
            .bearer
            .is_none()
    );
}

#[test]
fn list_view_reports_signed_in_and_needs_sign_in_status() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), challenge_factory());
    let id = add_http(&runtime, "docs");

    assert!(!runtime.list_mcp_servers().unwrap()[0].signed_in);
    assert!(matches!(
        runtime.test_mcp_server(&id, String::new()),
        Err(McpRuntimeError::TestFailed { .. })
    ));
    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.status, "needs_sign_in");

    McpOAuthStore::new(&runtime.vault, &id)
        .unwrap()
        .save(&credential(None, "fake-access"))
        .unwrap();
    assert!(runtime.list_mcp_servers().unwrap().remove(0).signed_in);
}

#[test]
fn map_oauth_and_manager_errors_use_fixed_runtime_errors() {
    let cases = [
        (OAuthError::Timeout, McpRuntimeError::SignInTimedOut),
        (OAuthError::Cancelled, McpRuntimeError::SignInCancelled),
        (OAuthError::Denied, McpRuntimeError::SignInDenied),
        (OAuthError::Discovery, McpRuntimeError::SignInFailed),
        (OAuthError::Registration, McpRuntimeError::SignInFailed),
        (OAuthError::NeedsClientId, McpRuntimeError::SignInFailed),
        (OAuthError::Exchange, McpRuntimeError::SignInFailed),
        (OAuthError::Storage, McpRuntimeError::SignInFailed),
        (OAuthError::Invalid, McpRuntimeError::SignInFailed),
    ];
    for (error, expected) in cases {
        assert_eq!(
            std::mem::discriminant(&map_oauth(error)),
            std::mem::discriminant(&expected)
        );
    }
    assert!(matches!(
        super::map_manager_error("MCP server needs sign in. Open Settings, MCP servers, and tap Sign in."),
        McpRuntimeError::TestFailed { reason } if reason == "The MCP server needs sign in. Open Settings, MCP servers, and tap Sign in."
    ));
    assert!(matches!(
        super::map_manager_error("HTTP status 401"),
        McpRuntimeError::Unauthorized
    ));
    assert_eq!(
        McpRuntimeError::SignInFailed.to_string(),
        "MCP sign-in failed"
    );
    assert_eq!(
        McpRuntimeError::SignInCancelled.to_string(),
        "MCP sign-in was cancelled"
    );
    assert_eq!(
        McpRuntimeError::SignInTimedOut.to_string(),
        "MCP sign-in timed out"
    );
    assert_eq!(
        McpRuntimeError::SignInDenied.to_string(),
        "MCP sign-in was denied"
    );
}

#[test]
fn sign_in_start_debug_hides_url_and_id() {
    let value = McpSignInStart::Ready {
        sign_in_id: "fake-sign-in-id".into(),
        authorize_url: "https://auth.example.test/authorize?code=fake-code".into(),
    };

    assert_eq!(format!("{value:?}"), "Ready");
    assert!(!format!("{value:?}").contains("fake-sign-in-id"));
    assert!(!format!("{value:?}").contains("fake-code"));
}

#[test]
fn begin_refuses_placeholder_stdio_and_unknown_servers() {
    // The seams record every probe and every OAuth request, so a refusal must leave both empty.
    let (_dir, runtime, http, probes, _id) = ready_flow_runtime();
    let placeholder = runtime
        .add_mcp_server(
            "templated",
            "https://example.test/${API_KEY}",
            Vec::new(),
            vec![crate::mcp_types::McpUrlSecretInput {
                name: "API_KEY".into(),
                value: "fake-key".into(),
            }],
        )
        .unwrap();

    assert!(matches!(
        runtime.begin_mcp_sign_in(placeholder, None, None),
        Err(McpRuntimeError::SignInFailed)
    ));
    assert!(probes.lock().unwrap().is_empty());
    assert!(http.requests.lock().unwrap().is_empty());
    let stdio = runtime
        .add_stdio_mcp_server("local", "node", Vec::new(), Vec::new())
        .unwrap();
    assert!(matches!(
        runtime.begin_mcp_sign_in(stdio, None, None),
        Err(McpRuntimeError::InvalidUrl)
    ));
    assert!(matches!(
        runtime.begin_mcp_sign_in("missing".into(), None, None),
        Err(McpRuntimeError::NotFound)
    ));
}

#[test]
fn sign_out_clears_credential_and_revokes_when_configured() {
    let dir = tempfile::tempdir().unwrap();
    let mut runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let http = MockOAuthHttp::new();
    set_oauth_http(&mut runtime, Arc::clone(&http));
    McpOAuthStore::new(&runtime.vault, &id)
        .unwrap()
        .save(&credential(
            Some("https://auth.example.test/revoke"),
            "fake-access",
        ))
        .unwrap();
    // The runtime's own manager holds the signed-in definition first.
    let store = runtime.store().unwrap();
    let server = store.load_mcp_server(&id).unwrap().unwrap();
    let definition = super::definition_from_store(&store, &runtime.vault, &server).unwrap();
    runtime
        .runtime
        .block_on(runtime.manager.upsert(definition))
        .unwrap();
    assert!(
        runtime
            .manager
            .config_stamp(&id)
            .unwrap()
            .contains("\"bearer\":true")
    );

    runtime.sign_out_mcp_server(id.clone()).unwrap();

    assert!(
        runtime
            .manager
            .config_stamp(&id)
            .unwrap()
            .contains("\"bearer\":false")
    );
    assert!(
        McpOAuthStore::new(&runtime.vault, &id)
            .unwrap()
            .load()
            .unwrap()
            .is_none()
    );
    assert_eq!(
        http.requests.lock().unwrap()[0].url,
        "https://auth.example.test/revoke"
    );
}

#[test]
fn loopback_probe_factory_and_oauth_http_are_injectable() {
    let dir = tempfile::tempdir().unwrap();
    let mut runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp?key=fake-key#fragment",
            Vec::new(),
            Vec::new(),
        )
        .unwrap();
    let http = MockOAuthHttp::new();
    set_oauth_http(&mut runtime, Arc::clone(&http));
    let probes = Arc::new(Mutex::new(Vec::new()));
    set_oauth_factory(&mut runtime, discovery_factory(Arc::clone(&probes)));

    let result = runtime.begin_mcp_sign_in(
        id,
        Some("fake-client".into()),
        Some("fake-client-secret".into()),
    );
    let McpSignInStart::Ready { authorize_url, .. } = result.unwrap() else {
        panic!("expected ready sign-in");
    };
    assert_eq!(
        http.requests.lock().unwrap()[0].url,
        "https://auth.example.test/meta"
    );
    assert_eq!(
        probes.lock().unwrap()[0],
        "https://example.test/mcp?key=fake-key#fragment"
    );
    assert!(http.requests.lock().unwrap().iter().all(|request| {
        !request.url.contains("fake-key")
            && request
                .form
                .iter()
                .all(|(_, value)| !value.contains("fake-key"))
    }));
    let parsed = reqwest::Url::parse(&authorize_url).unwrap();
    assert_eq!(
        parsed
            .query_pairs()
            .find(|(name, _)| name == "resource")
            .unwrap()
            .1,
        "https://example.test/mcp"
    );
}

#[test]
fn loopback_begin_returns_ready_and_cancelled_id_is_not_found() {
    let (_dir, runtime, http, _, id) = ready_flow_runtime();
    let result = runtime
        .begin_mcp_sign_in(id, Some("fake-client".into()), None)
        .unwrap();
    let McpSignInStart::Ready { sign_in_id, .. } = result else {
        panic!("expected ready sign-in");
    };
    runtime.cancel_mcp_sign_in(sign_in_id.clone());

    assert!(matches!(
        runtime.wait_mcp_sign_in(sign_in_id),
        Err(McpRuntimeError::NotFound)
    ));
    assert!(http.requests.lock().unwrap().len() >= 2);
}

#[test]
fn loopback_cancel_after_start_wait_stops_with_sign_in_cancelled() {
    let (_dir, runtime, _, _, id) = ready_flow_runtime();
    let result = runtime
        .begin_mcp_sign_in(id, Some("fake-client".into()), None)
        .unwrap();
    let McpSignInStart::Ready { sign_in_id, .. } = result else {
        panic!("expected ready sign-in");
    };
    let waiting = Arc::clone(&runtime);
    let id = sign_in_id.clone();
    let task = std::thread::spawn(move || waiting.wait_mcp_sign_in(id));
    // Cancel only once the wait is registered, or the cancel would hit a pending entry instead.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !runtime.oauth_registry.is_active(&sign_in_id) {
        assert!(
            std::time::Instant::now() < deadline,
            "the wait never started"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    runtime.cancel_mcp_sign_in(sign_in_id);

    assert!(matches!(
        task.join().unwrap(),
        Err(McpRuntimeError::SignInCancelled)
    ));
}

#[test]
fn loopback_registry_evicts_the_oldest_of_five_pending_sign_ins() {
    let (_dir, runtime, _, _, id) = ready_flow_runtime();
    let mut ids = Vec::new();
    for _ in 0..5 {
        let result = runtime
            .begin_mcp_sign_in(id.clone(), Some("fake-client".into()), None)
            .unwrap();
        let McpSignInStart::Ready { sign_in_id, .. } = result else {
            panic!("expected ready sign-in");
        };
        ids.push(sign_in_id);
    }

    assert!(matches!(
        runtime.wait_mcp_sign_in(ids[0].clone()),
        Err(McpRuntimeError::NotFound)
    ));
    for id in ids.into_iter().skip(1) {
        runtime.cancel_mcp_sign_in(id);
    }
}

#[test]
fn loopback_sign_in_success_saves_credential_and_syncs_manager() {
    let (_dir, runtime, _, _, id) = ready_flow_runtime();
    let server_id = id.clone();
    let result = runtime
        .begin_mcp_sign_in(id, Some("fake-client".into()), None)
        .unwrap();
    let McpSignInStart::Ready {
        sign_in_id,
        authorize_url,
    } = result
    else {
        panic!("expected ready sign-in");
    };
    let parsed = reqwest::Url::parse(&authorize_url).unwrap();
    let redirect = parsed
        .query_pairs()
        .find(|(name, _)| name == "redirect_uri")
        .map(|(_, value)| value.into_owned())
        .unwrap();
    let state = parsed
        .query_pairs()
        .find(|(name, _)| name == "state")
        .map(|(_, value)| value.into_owned())
        .unwrap();
    let browser = spawn_browser(&redirect, &state);
    runtime.wait_mcp_sign_in(sign_in_id).unwrap();
    let response = String::from_utf8(browser.join().unwrap()).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"));

    let store = McpOAuthStore::new(&runtime.vault, &server_id).unwrap();
    assert!(store.load().unwrap().is_some());
    assert!(
        runtime
            .manager
            .config_stamp(&server_id)
            .unwrap()
            .contains("\"bearer\":true")
    );
}

/// Plays the browser: it sends the redirect on its own thread, because the listener only
/// serves it while the wait runs.
fn spawn_browser(redirect: &str, state: &str) -> std::thread::JoinHandle<Vec<u8>> {
    let issuer = "https://auth.example.test";
    let query = format!("/callback?code=fake-code&state={state}&iss={issuer}");
    let redirect_url = reqwest::Url::parse(redirect).unwrap();
    let host = redirect_url.host_str().unwrap().to_owned();
    let port = redirect_url.port().unwrap();
    std::thread::spawn(move || {
        let mut socket = TcpStream::connect((host.as_str(), port)).unwrap();
        write!(
            socket,
            "GET {query} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n"
        )
        .unwrap();
        let mut response = Vec::new();
        socket.read_to_end(&mut response).unwrap();
        response
    })
}

fn credential(revocation_endpoint: Option<&str>, access_token: &str) -> OAuthCredential {
    OAuthCredential {
        issuer: "https://auth.example.test".into(),
        token_endpoint: "https://auth.example.test/token".into(),
        revocation_endpoint: revocation_endpoint.map(str::to_owned),
        client_id: "fake-client".into(),
        client_secret: None,
        access_token: Secret::from_text(access_token),
        refresh_token: Some(Secret::from_text("fake-refresh")),
        expires_at_ms: i64::MAX,
        scope: None,
        resource: "https://example.test/mcp".into(),
    }
}

fn set_oauth_http(runtime: &mut Arc<super::McpRuntime>, http: Arc<MockOAuthHttp>) {
    Arc::get_mut(runtime).unwrap().oauth_http = http;
}

fn set_oauth_factory(runtime: &mut Arc<super::McpRuntime>, factory: McpTransportFactory) {
    Arc::get_mut(runtime).unwrap().oauth_factory = factory;
}

fn challenge_factory() -> McpTransportFactory {
    Arc::new(|_| Ok(Arc::new(ChallengeTransport) as Arc<dyn tether_mcp::McpTransport>))
}

struct ChallengeTransport;

impl tether_mcp::McpTransport for ChallengeTransport {
    fn post(&self, _request: tether_mcp::HttpPost) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(challenge_reply()) })
    }

    fn delete(&self, _request: tether_mcp::HttpDelete) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

fn discovery_factory(probes: Arc<Mutex<Vec<String>>>) -> McpTransportFactory {
    Arc::new(move |_| {
        Ok(Arc::new(ObservedChallengeTransport {
            probes: Arc::clone(&probes),
        }) as Arc<dyn tether_mcp::McpTransport>)
    })
}

struct ObservedChallengeTransport {
    probes: Arc<Mutex<Vec<String>>>,
}

impl tether_mcp::McpTransport for ObservedChallengeTransport {
    fn post(&self, request: tether_mcp::HttpPost) -> tether_mcp::TransportFuture {
        self.probes.lock().unwrap().push(request.url);
        Box::pin(async { Ok(challenge_reply()) })
    }

    fn delete(&self, _request: tether_mcp::HttpDelete) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

fn challenge_reply() -> tether_mcp::HttpReply {
    tether_mcp::HttpReply {
        status: 401,
        headers: vec![(
            "WWW-Authenticate".into(),
            "Bearer resource_metadata=\"https://auth.example.test/meta\"".into(),
        )],
        body: tether_mcp::BodyStream::from_chunks(Vec::new()),
    }
}

fn empty_reply(status: u16) -> tether_mcp::HttpReply {
    tether_mcp::HttpReply {
        status,
        headers: Vec::new(),
        body: tether_mcp::BodyStream::from_chunks(Vec::new()),
    }
}

type ReadyFlowFixture = (
    tempfile::TempDir,
    Arc<super::McpRuntime>,
    Arc<MockOAuthHttp>,
    Arc<Mutex<Vec<String>>>,
    String,
);

fn ready_flow_runtime() -> ReadyFlowFixture {
    let dir = tempfile::tempdir().unwrap();
    let mut runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let http = MockOAuthHttp::new();
    set_oauth_http(&mut runtime, Arc::clone(&http));
    let probes = Arc::new(Mutex::new(Vec::new()));
    set_oauth_factory(&mut runtime, discovery_factory(Arc::clone(&probes)));
    (dir, runtime, http, probes, id)
}
