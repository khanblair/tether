use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tether_secrets::Secret;
use tokio::sync::Mutex;

use super::challenge::parse_bearer_challenge;
use super::credential::{CredentialStore, OAuthCredential, origin_for_url};
use super::http::OAuthHttp;
use super::token::{TokenError, refresh};
use crate::transport::{
    HttpDelete, HttpGet, HttpPost, HttpReply, McpError, McpTransport, TransportFuture,
};

/// A boxed future returned by a Bearer token provider.
pub type BearerFuture = Pin<Box<dyn Future<Output = Result<Option<Secret>, McpError>> + Send>>;

/// Supplies an access token for one MCP resource.
pub trait BearerProvider: Send + Sync {
    /// Returns the current token, optionally forcing a refresh.
    fn token(&self, force_refresh: bool) -> BearerFuture;
}

/// A credential-store-backed Bearer provider.
pub struct StoredBearer {
    store: Arc<dyn CredentialStore>,
    http: Arc<dyn OAuthHttp>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    server: String,
    origin: String,
    refresh_lock: Arc<Mutex<()>>,
}

impl StoredBearer {
    /// Creates a provider with an injected store, HTTP seam, and clock.
    pub fn new(
        store: Arc<dyn CredentialStore>,
        http: Arc<dyn OAuthHttp>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        server: impl Into<String>,
        origin: impl Into<String>,
    ) -> Self {
        Self {
            store,
            http,
            clock,
            server: server.into(),
            origin: origin.into(),
            refresh_lock: Arc::new(Mutex::new(())),
        }
    }

    async fn token_inner(&self, force_refresh: bool) -> Result<Option<Secret>, McpError> {
        let initial = self.load()?;
        let Some(initial) = initial else {
            return Ok(None);
        };
        if origin_for_url(&initial.resource).as_deref() != Some(self.origin.as_str()) {
            return Ok(None);
        }
        let now = (self.clock)();
        if !force_refresh && !initial.needs_refresh(now) {
            return Ok(Some(clone_secret(&initial.access_token)));
        }
        let _guard = self.refresh_lock.lock().await;
        let current = self.load()?;
        let Some(current) = current else {
            return Ok(None);
        };
        if origin_for_url(&current.resource).as_deref() != Some(self.origin.as_str()) {
            return Ok(None);
        }
        let now = (self.clock)();
        if !force_refresh && !current.needs_refresh(now) {
            return Ok(Some(clone_secret(&current.access_token)));
        }
        if force_refresh && credential_changed(&initial, &current) {
            return Ok(Some(clone_secret(&current.access_token)));
        }
        if current.refresh_token.is_none() {
            return Ok(Some(clone_secret(&current.access_token)));
        }
        self.refresh_credential(current, now).await
    }

    async fn refresh_credential(
        &self,
        current: OAuthCredential,
        now: i64,
    ) -> Result<Option<Secret>, McpError> {
        let result = refresh(self.http.as_ref(), &current).await;
        match result {
            Ok(tokens) => self.save_refreshed(current, tokens, now),
            Err(TokenError::InvalidGrant) => self.handle_invalid_grant(&current),
            Err(TokenError::Transient) if current.expires_at_ms > now => {
                Ok(Some(clone_secret(&current.access_token)))
            }
            Err(TokenError::Transient) => Err(self.network_error("access token expired")),
            Err(TokenError::Rejected) => Err(self.network_error("token refresh rejected")),
        }
    }

    fn save_refreshed(
        &self,
        current: OAuthCredential,
        tokens: super::token::TokenSet,
        now: i64,
    ) -> Result<Option<Secret>, McpError> {
        let refresh_token = tokens
            .refresh_token
            .or_else(|| current.refresh_token.map(|token| clone_secret(&token)));
        let updated = OAuthCredential {
            issuer: current.issuer,
            token_endpoint: current.token_endpoint,
            revocation_endpoint: current.revocation_endpoint,
            client_id: current.client_id,
            client_secret: current.client_secret,
            access_token: tokens.access_token,
            refresh_token,
            expires_at_ms: now.saturating_add(tokens.expires_in.saturating_mul(1000)),
            scope: tokens.scope.or(current.scope),
            resource: current.resource,
        };
        self.store
            .save(&updated)
            .map_err(|_| self.network_error("cannot save credential"))?;
        Ok(Some(clone_secret(&updated.access_token)))
    }

    fn handle_invalid_grant(&self, current: &OAuthCredential) -> Result<Option<Secret>, McpError> {
        let stored = self
            .store
            .load()
            .map_err(|_| self.network_error("cannot load credential"))?;
        if let Some(token) = replacement_access_token(current, stored) {
            return Ok(Some(token));
        }
        self.store
            .clear()
            .map_err(|_| self.network_error("cannot clear credential"))?;
        Ok(None)
    }

    fn load(&self) -> Result<Option<OAuthCredential>, McpError> {
        self.store
            .load()
            .map_err(|_| self.network_error("cannot load credential"))
    }

    fn network_error(&self, message: &str) -> McpError {
        McpError::Network {
            server: self.server.clone(),
            message: message.to_owned(),
        }
    }
}

impl BearerProvider for StoredBearer {
    fn token(&self, force_refresh: bool) -> BearerFuture {
        let provider = Self {
            store: Arc::clone(&self.store),
            http: Arc::clone(&self.http),
            clock: Arc::clone(&self.clock),
            server: self.server.clone(),
            origin: self.origin.clone(),
            refresh_lock: Arc::clone(&self.refresh_lock),
        };
        Box::pin(async move { provider.token_inner(force_refresh).await })
    }
}

/// An MCP transport that adds an OAuth Bearer token at one origin.
pub struct OAuthTransport {
    inner: Arc<dyn McpTransport>,
    provider: Arc<dyn BearerProvider>,
    origin: String,
}

impl OAuthTransport {
    /// Creates an OAuth decorator for one protected resource origin.
    pub fn new(
        inner: Arc<dyn McpTransport>,
        provider: Arc<dyn BearerProvider>,
        origin: impl Into<String>,
    ) -> Self {
        Self {
            inner,
            provider,
            origin: origin.into(),
        }
    }
}

impl McpTransport for OAuthTransport {
    fn get(&self, request: HttpGet) -> TransportFuture {
        let inner = Arc::clone(&self.inner);
        let provider = Arc::clone(&self.provider);
        let origin = self.origin.clone();
        Box::pin(async move { Self::send_get(inner, provider, origin, request).await })
    }

    fn post(&self, request: HttpPost) -> TransportFuture {
        let inner = Arc::clone(&self.inner);
        let provider = Arc::clone(&self.provider);
        let origin = self.origin.clone();
        Box::pin(async move { Self::send_post(inner, provider, origin, request).await })
    }

    fn delete(&self, request: HttpDelete) -> TransportFuture {
        let inner = Arc::clone(&self.inner);
        let provider = Arc::clone(&self.provider);
        let origin = self.origin.clone();
        Box::pin(async move { Self::send_delete(inner, provider, origin, request).await })
    }

    fn close(&self) {
        self.inner.close();
    }
}

impl OAuthTransport {
    async fn send_get(
        inner: Arc<dyn McpTransport>,
        provider: Arc<dyn BearerProvider>,
        origin: String,
        request: HttpGet,
    ) -> Result<HttpReply, McpError> {
        let original = request.clone();
        let Some(token) = token_for(&provider, &origin, &request.url, &request.headers).await?
        else {
            return inner.get(request).await;
        };
        let decorated = add_token(request, &token)?;
        let first = inner.get(decorated).await?;
        if !retryable(&first) {
            return Ok(first);
        }
        retry_get(inner, provider, original, first).await
    }

    async fn send_post(
        inner: Arc<dyn McpTransport>,
        provider: Arc<dyn BearerProvider>,
        origin: String,
        request: HttpPost,
    ) -> Result<HttpReply, McpError> {
        let original = request.clone();
        let Some(token) = token_for(&provider, &origin, &request.url, &request.headers).await?
        else {
            return inner.post(request).await;
        };
        let decorated = add_token(request, &token)?;
        let first = inner.post(decorated).await?;
        if !retryable(&first) {
            return Ok(first);
        }
        retry_post(inner, provider, original, first).await
    }

    async fn send_delete(
        inner: Arc<dyn McpTransport>,
        provider: Arc<dyn BearerProvider>,
        origin: String,
        request: HttpDelete,
    ) -> Result<HttpReply, McpError> {
        let original = request.clone();
        let Some(token) = token_for(&provider, &origin, &request.url, &request.headers).await?
        else {
            return inner.delete(request).await;
        };
        let decorated = add_token(request, &token)?;
        let first = inner.delete(decorated).await?;
        if !retryable(&first) {
            return Ok(first);
        }
        retry_delete(inner, provider, original, first).await
    }
}

async fn retry_get(
    inner: Arc<dyn McpTransport>,
    provider: Arc<dyn BearerProvider>,
    request: HttpGet,
    first: HttpReply,
) -> Result<HttpReply, McpError> {
    let Some(token) = provider.token(true).await? else {
        return Ok(first);
    };
    inner.get(add_token(request, &token)?).await
}

async fn retry_post(
    inner: Arc<dyn McpTransport>,
    provider: Arc<dyn BearerProvider>,
    request: HttpPost,
    first: HttpReply,
) -> Result<HttpReply, McpError> {
    let Some(token) = provider.token(true).await? else {
        return Ok(first);
    };
    inner.post(add_token(request, &token)?).await
}

async fn retry_delete(
    inner: Arc<dyn McpTransport>,
    provider: Arc<dyn BearerProvider>,
    request: HttpDelete,
    first: HttpReply,
) -> Result<HttpReply, McpError> {
    let Some(token) = provider.token(true).await? else {
        return Ok(first);
    };
    inner.delete(add_token(request, &token)?).await
}

async fn token_for(
    provider: &Arc<dyn BearerProvider>,
    origin: &str,
    url: &str,
    headers: &[(String, String)],
) -> Result<Option<Secret>, McpError> {
    if origin_for_url(url).as_deref() != Some(origin)
        || headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("authorization"))
    {
        return Ok(None);
    }
    provider.token(false).await
}

fn retryable(reply: &HttpReply) -> bool {
    reply.status == 401
        && reply.headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("www-authenticate")
                && parse_bearer_challenge(value).ok().flatten().is_some()
        })
}

fn add_token<T: HeaderRequest>(mut request: T, token: &Secret) -> Result<T, McpError> {
    let value = token.expose_text().map_err(|_| McpError::Network {
        server: "unknown".to_owned(),
        message: "invalid access token".to_owned(),
    })?;
    request
        .headers_mut()
        .push(("Authorization".to_owned(), format!("Bearer {value}")));
    Ok(request)
}

trait HeaderRequest {
    fn headers_mut(&mut self) -> &mut Vec<(String, String)>;
}

impl HeaderRequest for HttpGet {
    fn headers_mut(&mut self) -> &mut Vec<(String, String)> {
        &mut self.headers
    }
}

impl HeaderRequest for HttpPost {
    fn headers_mut(&mut self) -> &mut Vec<(String, String)> {
        &mut self.headers
    }
}

impl HeaderRequest for HttpDelete {
    fn headers_mut(&mut self) -> &mut Vec<(String, String)> {
        &mut self.headers
    }
}

fn clone_secret(secret: &Secret) -> Secret {
    Secret::new(secret.expose().to_vec())
}

fn credential_changed(before: &OAuthCredential, after: &OAuthCredential) -> bool {
    before.access_token.expose() != after.access_token.expose()
        || before.expires_at_ms != after.expires_at_ms
}

fn replacement_access_token(
    current: &OAuthCredential,
    stored: Option<OAuthCredential>,
) -> Option<Secret> {
    stored
        .filter(|stored| credential_changed(current, stored))
        .map(|stored| clone_secret(&stored.access_token))
}
