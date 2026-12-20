use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use tether_secrets::Secret;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use super::authorize::{build_authorization_url, has_exact_state, validate_redirect};
use super::challenge::BearerChallenge;
use super::credential::{CredentialStore, OAuthCredential};
use super::discovery::{Discovery, canonical_resource, discover};
use super::flow_helpers::{
    map_authorize, map_discovery, map_listener, map_pkce, map_registration, revoke,
};
use super::http::OAuthHttp;
use super::listener::LoopbackListener;
use super::pkce::Pkce;
use super::registration::{RegisteredClient, register};
use super::token::exchange_code;

const MAX_CLIENT_ID_BYTES: usize = 512;
const MAX_CLIENT_SECRET_BYTES: usize = 1024;
const MAX_SCOPE_BYTES: usize = 8 * 1024;

/// Fixed errors returned by the OAuth sign-in flow.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum OAuthError {
    /// Metadata discovery failed.
    #[error("OAuth discovery failed")]
    Discovery,
    /// Client registration failed.
    #[error("OAuth registration failed")]
    Registration,
    /// A client id is needed from the person.
    #[error("OAuth client id is needed")]
    NeedsClientId,
    /// The login service denied or rejected the redirect.
    #[error("OAuth sign-in was denied")]
    Denied,
    /// The browser redirect timed out.
    #[error("OAuth sign-in timed out")]
    Timeout,
    /// The browser redirect was cancelled.
    #[error("OAuth sign-in was cancelled")]
    Cancelled,
    /// The token exchange failed.
    #[error("OAuth token exchange failed")]
    Exchange,
    /// Credential storage failed.
    #[error("OAuth credential storage failed")]
    Storage,
    /// The sign-in request was invalid.
    #[error("OAuth sign-in request is invalid")]
    Invalid,
}

/// An optional client supplied by the person.
pub struct PastedClient {
    /// The OAuth client id.
    pub client_id: String,
    /// The optional OAuth client secret.
    pub client_secret: Option<Secret>,
}

impl fmt::Debug for PastedClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PastedClient")
            .field("client_id", &"<set>")
            .field("client_secret", &self.client_secret.is_some())
            .finish()
    }
}

/// Inputs for an OAuth sign-in.
pub struct SignInRequest {
    /// The saved server URL template.
    pub server_url: String,
    /// The Bearer challenge returned by the server, if one was seen.
    pub challenge: Option<BearerChallenge>,
    /// A client pasted by the person.
    pub client: Option<PastedClient>,
    /// Extra scopes requested by the person.
    pub extra_scope: Option<String>,
}

/// The result of starting a sign-in.
#[expect(
    clippy::large_enum_variant,
    reason = "Ready owns the listener and flow state until the browser returns."
)]
pub enum Begin {
    /// The browser can be opened and the redirect awaited.
    Ready(PendingSignIn),
    /// The login service needs a client id from the person.
    NeedsClientId {
        /// The host that owns the authorization endpoint.
        host: String,
    },
}

/// State kept between opening the browser and receiving its redirect.
pub struct PendingSignIn {
    authorization_url: String,
    listener: LoopbackListener,
    pkce: Pkce,
    state: String,
    discovery: Discovery,
    client: RegisteredClient,
    redirect_uri: String,
    resource: String,
    scope: Option<String>,
}

impl fmt::Debug for PendingSignIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PendingSignIn")
    }
}

impl PendingSignIn {
    /// Returns the URL to open in the browser.
    #[must_use]
    pub fn authorize_url(&self) -> &str {
        &self.authorization_url
    }
}

/// Runs OAuth discovery, browser sign-in, token exchange, and sign-out.
pub struct OAuthFlow {
    http: Arc<dyn OAuthHttp>,
    store: Arc<dyn CredentialStore>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl OAuthFlow {
    /// Creates a flow with injected HTTP, storage, and clock seams.
    #[must_use]
    pub fn new(
        http: Arc<dyn OAuthHttp>,
        store: Arc<dyn CredentialStore>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self { http, store, clock }
    }

    /// Starts discovery and prepares a browser authorization request.
    ///
    /// # Errors
    /// Returns a fixed error when discovery, registration, random generation, or validation fails.
    pub async fn begin(&self, request: SignInRequest) -> Result<Begin, OAuthError> {
        let server_url = strip_query_and_fragment(&request.server_url)?;
        let resource = canonical_resource(&server_url).map_err(|_| OAuthError::Discovery)?;
        let discovery = discover(self.http.as_ref(), &resource, request.challenge.as_ref())
            .await
            .map_err(map_discovery)?;
        let listener = LoopbackListener::bind()
            .await
            .map_err(|_| OAuthError::Invalid)?;
        let redirect_uri = listener.redirect_uri();
        let client = match request.client {
            Some(client) => pasted_client(client)?,
            None => match discovery.registration_endpoint {
                Some(_) => register(self.http.as_ref(), &discovery, &redirect_uri)
                    .await
                    .map_err(map_registration)?,
                None => return needs_client_id(listener, &discovery),
            },
        };
        let pkce = Pkce::generate().map_err(map_pkce)?;
        let advertised_scope = discovery.scopes.as_ref().map(|scopes| scopes.join(" "));
        let requested_scope = request
            .challenge
            .as_ref()
            .and_then(|challenge| challenge.scope.clone())
            .or(advertised_scope);
        let scope = scope_union(requested_scope.as_deref(), request.extra_scope.as_deref())?;
        let authorization_url = build_authorization_url(
            &discovery,
            &client.client_id,
            &redirect_uri,
            &pkce,
            pkce.state(),
            scope.as_deref(),
        )
        .map_err(|_| OAuthError::Invalid)?;
        Ok(Begin::Ready(PendingSignIn {
            authorization_url,
            listener,
            state: pkce.state().to_owned(),
            pkce,
            discovery,
            client,
            redirect_uri,
            resource,
            scope,
        }))
    }

    /// Waits for the browser redirect and stores the exchanged credential.
    ///
    /// # Errors
    /// Returns a fixed error when the redirect, token exchange, or credential store fails.
    pub async fn complete(
        &self,
        pending: PendingSignIn,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<(), OAuthError> {
        let state = pending.state.clone();
        let query = pending
            .listener
            .wait(timeout, cancel, &move |query| {
                has_exact_state(query, &state)
            })
            .await
            .map_err(map_listener)?;
        let code = validate_redirect(
            &query,
            &pending.state,
            &pending.discovery.issuer,
            pending.discovery.iss_parameter_supported,
        )
        .map_err(map_authorize)?;
        let tokens = exchange_code(
            self.http.as_ref(),
            &pending.discovery,
            &pending.client.client_id,
            pending.client.client_secret.as_ref(),
            &code,
            &pending.redirect_uri,
            pending.pkce.verifier(),
        )
        .await
        .map_err(|_| OAuthError::Exchange)?;
        let credential = OAuthCredential {
            issuer: pending.discovery.issuer,
            token_endpoint: pending.discovery.token_endpoint,
            revocation_endpoint: pending.discovery.revocation_endpoint,
            client_id: pending.client.client_id,
            client_secret: pending.client.client_secret,
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            expires_at_ms: (self.clock)().saturating_add(tokens.expires_in.saturating_mul(1_000)),
            scope: tokens.scope.or(pending.scope),
            resource: pending.resource,
        };
        self.store
            .save(&credential)
            .map_err(|_| OAuthError::Storage)
    }

    /// Revokes the saved credential when possible and always clears it.
    ///
    /// # Errors
    /// Returns a fixed error when loading or clearing the credential fails.
    pub async fn sign_out(&self) -> Result<(), OAuthError> {
        let credential = self.store.load().map_err(|_| OAuthError::Storage)?;
        if let Some(credential) = credential {
            revoke(self.http.as_ref(), &credential).await;
        }
        self.store.clear().map_err(|_| OAuthError::Storage)
    }
}

fn strip_query_and_fragment(value: &str) -> Result<String, OAuthError> {
    let mut url = Url::parse(value).map_err(|_| OAuthError::Invalid)?;
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.into())
}

fn pasted_client(client: PastedClient) -> Result<RegisteredClient, OAuthError> {
    validate_text(&client.client_id, MAX_CLIENT_ID_BYTES, false)?;
    if let Some(secret) = &client.client_secret {
        let value = secret.expose_text().map_err(|_| OAuthError::Invalid)?;
        validate_text(value, MAX_CLIENT_SECRET_BYTES, true)?;
    }
    Ok(RegisteredClient {
        client_id: client.client_id,
        client_secret: client.client_secret,
    })
}

fn validate_text(value: &str, max: usize, allow_empty: bool) -> Result<(), OAuthError> {
    if value.len() > max
        || (!allow_empty && value.is_empty())
        || value.chars().any(char::is_control)
    {
        return Err(OAuthError::Invalid);
    }
    Ok(())
}

fn needs_client_id(listener: LoopbackListener, discovery: &Discovery) -> Result<Begin, OAuthError> {
    let host = Url::parse(&discovery.authorization_endpoint)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .ok_or(OAuthError::Invalid);
    drop(listener);
    host.map(|host| Begin::NeedsClientId { host })
}

fn scope_union(first: Option<&str>, extra: Option<&str>) -> Result<Option<String>, OAuthError> {
    let mut scopes = Vec::new();
    for value in [first, extra].into_iter().flatten() {
        if value.chars().any(char::is_control) {
            return Err(OAuthError::Invalid);
        }
        for scope in value.split_whitespace() {
            add_scope(&mut scopes, scope);
        }
    }
    let result = (!scopes.is_empty()).then(|| scopes.join(" "));
    if result
        .as_ref()
        .is_some_and(|value| value.len() > MAX_SCOPE_BYTES)
    {
        return Err(OAuthError::Invalid);
    }
    Ok(result)
}

fn add_scope(scopes: &mut Vec<String>, scope: &str) {
    if !scopes.iter().any(|saved| saved == scope) {
        scopes.push(scope.to_owned());
    }
}
