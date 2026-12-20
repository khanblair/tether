use std::sync::{Arc, Mutex};

use super::credential::{CredentialError, CredentialStore, OAuthCredential};
use super::http::{OAuthFuture, OAuthHttp, OAuthRequest, OAuthResponse};
use super::transport::{BearerProvider, StoredBearer};
use tether_secrets::Secret;

struct MemoryStore {
    value: Mutex<Option<Vec<u8>>>,
}

impl MemoryStore {
    fn new(credential: &OAuthCredential) -> Arc<Self> {
        Arc::new(Self {
            value: Mutex::new(Some(credential.to_bytes().unwrap())),
        })
    }

    fn current(&self) -> Option<OAuthCredential> {
        self.value
            .lock()
            .unwrap()
            .as_deref()
            .map(OAuthCredential::from_bytes)
            .transpose()
            .unwrap()
    }
}

impl CredentialStore for MemoryStore {
    fn load(&self) -> Result<Option<OAuthCredential>, CredentialError> {
        Ok(self.current())
    }

    fn save(&self, credential: &OAuthCredential) -> Result<(), CredentialError> {
        *self.value.lock().unwrap() = Some(credential.to_bytes()?);
        Ok(())
    }

    fn clear(&self) -> Result<(), CredentialError> {
        *self.value.lock().unwrap() = None;
        Ok(())
    }
}

struct InvalidGrantHttp {
    store: Arc<MemoryStore>,
    replacement: Mutex<Option<OAuthCredential>>,
}

impl OAuthHttp for InvalidGrantHttp {
    fn send(&self, _request: OAuthRequest) -> OAuthFuture {
        if let Some(replacement) = self.replacement.lock().unwrap().take() {
            self.store.save(&replacement).unwrap();
        }
        Box::pin(async {
            Ok(OAuthResponse {
                status: 400,
                headers: Vec::new(),
                body: br#"{"error":"invalid_grant"}"#.to_vec(),
            })
        })
    }
}

#[tokio::test]
async fn invalid_grant_keeps_a_credential_refreshed_by_another_instance() {
    let old = credential(1_000, "fake-old");
    let store = MemoryStore::new(&old);
    let replacement = credential(2_000, "fake-new");
    let http = Arc::new(InvalidGrantHttp {
        store: Arc::clone(&store),
        replacement: Mutex::new(Some(replacement)),
    });
    let provider = StoredBearer::new(
        store.clone(),
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );

    let token = provider.token(false).await.unwrap().unwrap();

    assert_eq!(token.expose_text().unwrap(), "fake-new");
    assert_eq!(
        store.current().unwrap().access_token.expose_text().unwrap(),
        "fake-new"
    );
}

#[tokio::test]
async fn invalid_grant_clears_an_unchanged_credential() {
    let old = credential(1_000, "fake-old");
    let store = MemoryStore::new(&old);
    let http = Arc::new(InvalidGrantHttp {
        store: Arc::clone(&store),
        replacement: Mutex::new(None),
    });
    let provider = StoredBearer::new(
        store.clone(),
        http,
        Arc::new(|| 1_000),
        "demo",
        "https://server.invalid",
    );

    assert!(provider.token(false).await.unwrap().is_none());
    assert!(store.current().is_none());
}

#[tokio::test]
async fn a_credential_for_another_origin_gives_no_token_and_no_refresh() {
    // A fresh token and an expired one, both saved for server.invalid, asked from other.invalid.
    for expires_at_ms in [10_000_000, 1_000] {
        let store = MemoryStore::new(&credential(expires_at_ms, "fake-old"));
        let http = Arc::new(InvalidGrantHttp {
            store: Arc::clone(&store),
            replacement: Mutex::new(None),
        });
        let provider = StoredBearer::new(
            store.clone(),
            http,
            Arc::new(|| 1_000),
            "demo",
            "https://other.invalid",
        );

        assert!(provider.token(false).await.unwrap().is_none());
        assert!(provider.token(true).await.unwrap().is_none());
        // A refresh would have ended in invalid_grant and cleared the record.
        assert!(store.current().is_some());
    }
}

fn credential(expires_at_ms: i64, access_token: &str) -> OAuthCredential {
    OAuthCredential {
        issuer: "https://issuer.invalid".into(),
        token_endpoint: "https://issuer.invalid/token".into(),
        revocation_endpoint: None,
        client_id: "fake-client".into(),
        client_secret: None,
        access_token: Secret::from_text(access_token),
        refresh_token: Some(Secret::from_text("fake-refresh")),
        expires_at_ms,
        scope: None,
        resource: "https://server.invalid/mcp".into(),
    }
}
