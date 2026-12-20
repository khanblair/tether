use std::sync::{Arc, Mutex};

use super::credential::{CredentialError, CredentialStore, OAuthCredential};
use super::http::{OAuthFuture, OAuthHttp, OAuthHttpError, OAuthRequest, OAuthResponse};
use super::transport::{BearerFuture, BearerProvider, OAuthTransport, StoredBearer};
use crate::{BodyStream, HttpDelete, HttpGet, HttpPost, HttpReply, McpTransport, TransportFuture};
use tether_secrets::Secret;

struct Store {
    bytes: Mutex<Option<Vec<u8>>>,
    saves: Mutex<usize>,
}

impl Store {
    fn new(credential: Option<OAuthCredential>) -> Self {
        Self {
            bytes: Mutex::new(credential.map(|value| value.to_bytes().unwrap())),
            saves: Mutex::new(0),
        }
    }
}

impl CredentialStore for Store {
    fn load(&self) -> Result<Option<OAuthCredential>, CredentialError> {
        self.bytes
            .lock()
            .unwrap()
            .as_deref()
            .map(OAuthCredential::from_bytes)
            .transpose()
    }

    fn save(&self, credential: &OAuthCredential) -> Result<(), CredentialError> {
        *self.saves.lock().unwrap() += 1;
        *self.bytes.lock().unwrap() = Some(credential.to_bytes()?);
        Ok(())
    }

    fn clear(&self) -> Result<(), CredentialError> {
        *self.bytes.lock().unwrap() = None;
        Ok(())
    }
}

struct OAuthMock {
    responses: Mutex<Vec<Result<OAuthResponse, OAuthHttpError>>>,
    calls: Mutex<usize>,
}

impl OAuthMock {
    fn new(responses: Vec<Result<OAuthResponse, OAuthHttpError>>) -> Self {
        Self {
            responses: Mutex::new(responses),
            calls: Mutex::new(0),
        }
    }
}

impl OAuthHttp for OAuthMock {
    fn send(&self, _request: OAuthRequest) -> OAuthFuture {
        *self.calls.lock().unwrap() += 1;
        let response = self.responses.lock().unwrap().remove(0);
        Box::pin(async move {
            tokio::task::yield_now().await;
            response
        })
    }
}

#[tokio::test]
async fn stored_bearer_refreshes_inside_the_window_and_saves_first() {
    let store = Arc::new(Store::new(Some(credential(1_000))));
    let http = Arc::new(OAuthMock::new(vec![json_response(
        200,
        r#"{"access_token":"fake-new-access","token_type":"bearer","expires_in":600,"refresh_token":"fake-new-refresh"}"#,
    )]));
    let provider = StoredBearer::new(
        Arc::clone(&store) as _,
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );
    let token = provider.token(false).await.unwrap().unwrap();
    assert_eq!(token.expose_text().unwrap(), "fake-new-access");
    let saved = store.load().unwrap().unwrap();
    assert_eq!(
        saved.refresh_token.unwrap().expose_text().unwrap(),
        "fake-new-refresh"
    );
    assert_eq!(*store.saves.lock().unwrap(), 1);
}

#[tokio::test]
async fn stored_bearer_single_flights_two_refreshes() {
    let store = Arc::new(Store::new(Some(credential(1_000))));
    let http = Arc::new(OAuthMock::new(vec![json_response(
        200,
        r#"{"access_token":"fake-new-access","token_type":"bearer","expires_in":600}"#,
    )]));
    let provider = Arc::new(StoredBearer::new(
        Arc::clone(&store) as _,
        Arc::clone(&http) as _,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    ));
    let (first, second) = tokio::join!(provider.token(true), provider.token(true));
    assert_eq!(
        first.unwrap().unwrap().expose_text().unwrap(),
        "fake-new-access"
    );
    assert_eq!(
        second.unwrap().unwrap().expose_text().unwrap(),
        "fake-new-access"
    );
    assert_eq!(*http.calls.lock().unwrap(), 1);
}

#[tokio::test]
async fn stored_bearer_invalid_grant_clears_and_transient_keeps_tokens() {
    let store = Arc::new(Store::new(Some(credential(1_000))));
    let http = Arc::new(OAuthMock::new(vec![json_response(
        400,
        r#"{"error":"invalid_grant"}"#,
    )]));
    let provider = StoredBearer::new(
        Arc::clone(&store) as _,
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );
    assert!(provider.token(false).await.unwrap().is_none());
    assert!(store.load().unwrap().is_none());

    let store = Arc::new(Store::new(Some(credential(2_000))));
    let http = Arc::new(OAuthMock::new(vec![Err(OAuthHttpError::Failed)]));
    let provider = StoredBearer::new(
        Arc::clone(&store) as _,
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );
    assert_eq!(
        provider
            .token(false)
            .await
            .unwrap()
            .unwrap()
            .expose_text()
            .unwrap(),
        "fake-access"
    );
    assert!(store.load().unwrap().is_some());
}

#[tokio::test]
async fn stored_bearer_without_a_credential_returns_none() {
    let store = Arc::new(Store::new(None));
    let http = Arc::new(OAuthMock::new(Vec::new()));
    let provider = StoredBearer::new(
        store,
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );
    assert!(provider.token(false).await.unwrap().is_none());
}

struct Provider {
    token: Secret,
    refreshed: Secret,
    force_calls: Mutex<usize>,
}

impl BearerProvider for Provider {
    fn token(&self, force_refresh: bool) -> BearerFuture {
        if force_refresh {
            *self.force_calls.lock().unwrap() += 1;
        }
        let token = Secret::new(
            if force_refresh {
                self.refreshed.expose()
            } else {
                self.token.expose()
            }
            .to_vec(),
        );
        Box::pin(async move { Ok(Some(token)) })
    }
}

struct McpMock {
    replies: Mutex<Vec<HttpReply>>,
    posts: Mutex<Vec<HttpPost>>,
}

impl McpMock {
    fn new(replies: Vec<HttpReply>) -> Self {
        Self {
            replies: Mutex::new(replies),
            posts: Mutex::new(Vec::new()),
        }
    }
    fn reply(&self) -> HttpReply {
        self.replies.lock().unwrap().remove(0)
    }
}

impl McpTransport for McpMock {
    fn get(&self, request: HttpGet) -> TransportFuture {
        let post = HttpPost {
            url: request.url,
            headers: request.headers,
            body: Vec::new(),
        };
        self.posts.lock().unwrap().push(post);
        let reply = self.reply();
        Box::pin(async move { Ok(reply) })
    }
    fn post(&self, request: HttpPost) -> TransportFuture {
        self.posts.lock().unwrap().push(request);
        let reply = self.reply();
        Box::pin(async move { Ok(reply) })
    }
    fn delete(&self, request: HttpDelete) -> TransportFuture {
        let post = HttpPost {
            url: request.url,
            headers: request.headers,
            body: Vec::new(),
        };
        self.posts.lock().unwrap().push(post);
        let reply = self.reply();
        Box::pin(async move { Ok(reply) })
    }
}

#[tokio::test]
async fn oauth_transport_scopes_tokens_and_retries_once() {
    let inner = Arc::new(McpMock::new(vec![
        reply(401, vec![("WWW-Authenticate", "Bearer")]),
        reply(200, Vec::new()),
    ]));
    let provider = Arc::new(Provider {
        token: Secret::from_text("fake-old"),
        refreshed: Secret::from_text("fake-new"),
        force_calls: Mutex::new(0),
    });
    let transport = OAuthTransport::new(inner.clone(), provider.clone(), "https://server.invalid");
    transport
        .post(HttpPost {
            url: "https://server.invalid/mcp".into(),
            headers: Vec::new(),
            body: Vec::new(),
        })
        .await
        .unwrap();
    let posts = inner.posts.lock().unwrap();
    assert_eq!(posts.len(), 2);
    assert!(
        posts[0]
            .headers
            .iter()
            .any(|(_, value)| value == "Bearer fake-old")
    );
    assert!(
        posts[1]
            .headers
            .iter()
            .any(|(_, value)| value == "Bearer fake-new")
    );
    assert_eq!(*provider.force_calls.lock().unwrap(), 1);
}

#[tokio::test]
async fn oauth_transport_does_not_cross_origins_or_override_auth() {
    let inner = Arc::new(McpMock::new(vec![
        reply(403, Vec::new()),
        reply(200, Vec::new()),
    ]));
    let provider = Arc::new(Provider {
        token: Secret::from_text("fake-old"),
        refreshed: Secret::from_text("fake-new"),
        force_calls: Mutex::new(0),
    });
    let transport = OAuthTransport::new(inner.clone(), provider, "https://server.invalid");
    transport
        .post(HttpPost {
            url: "https://other.invalid/mcp".into(),
            headers: Vec::new(),
            body: Vec::new(),
        })
        .await
        .unwrap();
    transport
        .post(HttpPost {
            url: "https://server.invalid/mcp".into(),
            headers: vec![("Authorization".into(), "Basic fake".into())],
            body: Vec::new(),
        })
        .await
        .unwrap();
    let posts = inner.posts.lock().unwrap();
    // Another origin gets no token. A request that sets its own Authorization keeps only that.
    assert_eq!(posts.len(), 2);
    assert_eq!(posts[0].headers.len(), 0);
    assert_eq!(
        posts[1].headers,
        vec![("Authorization".to_owned(), "Basic fake".to_owned())]
    );
}

fn credential(expires_at_ms: i64) -> OAuthCredential {
    OAuthCredential {
        issuer: "https://issuer.invalid".into(),
        token_endpoint: "https://issuer.invalid/token".into(),
        revocation_endpoint: None,
        client_id: "fake-client".into(),
        client_secret: None,
        access_token: Secret::from_text("fake-access"),
        refresh_token: Some(Secret::from_text("fake-refresh")),
        expires_at_ms,
        scope: None,
        resource: "https://server.invalid/mcp".into(),
    }
}

#[allow(clippy::unnecessary_wraps)]
fn json_response(status: u16, body: &str) -> Result<OAuthResponse, OAuthHttpError> {
    Ok(OAuthResponse {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    })
}

fn reply(status: u16, headers: Vec<(&str, &str)>) -> HttpReply {
    HttpReply {
        status,
        headers: headers
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}
