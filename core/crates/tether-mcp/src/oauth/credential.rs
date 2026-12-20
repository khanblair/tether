use std::fmt;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use tether_secrets::Secret;
use thiserror::Error;

const MAX_URL_BYTES: usize = 2048;
const MAX_CLIENT_ID_BYTES: usize = 512;
const MAX_SECRET_BYTES: usize = 8 * 1024;
const MAX_SCOPE_BYTES: usize = 8 * 1024;
const REFRESH_WINDOW_MS: i64 = 60_000;

/// A stored OAuth credential bound to one resource origin.
pub struct OAuthCredential {
    /// The authorization server issuer.
    pub issuer: String,
    /// The token endpoint.
    pub token_endpoint: String,
    /// The optional revocation endpoint.
    pub revocation_endpoint: Option<String>,
    /// The OAuth client identifier.
    pub client_id: String,
    /// The optional OAuth client secret.
    pub client_secret: Option<Secret>,
    /// The current access token.
    pub access_token: Secret,
    /// The optional refresh token.
    pub refresh_token: Option<Secret>,
    /// The access-token expiry in Unix milliseconds.
    pub expires_at_ms: i64,
    /// The granted scope.
    pub scope: Option<String>,
    /// The canonical protected resource URL.
    pub resource: String,
}

impl fmt::Debug for OAuthCredential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthCredential")
            .field("issuer", &"<set>")
            .field("token_endpoint", &"<set>")
            .field("revocation_endpoint", &self.revocation_endpoint.is_some())
            .field("client_id", &"<set>")
            .field("client_secret", &self.client_secret.is_some())
            .field("access_token", &"<set>")
            .field("refresh_token", &self.refresh_token.is_some())
            .field("expires_at_ms", &self.expires_at_ms)
            .field("scope", &self.scope.is_some())
            .field("resource", &"<set>")
            .finish()
    }
}

/// Errors while encoding or decoding an OAuth credential.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CredentialError {
    /// The credential was malformed or exceeded a bound.
    #[error("OAuth credential is invalid")]
    Invalid,
    /// A secret was not valid UTF-8.
    #[error("OAuth credential contains invalid secret bytes")]
    Secret,
    /// The credential store failed.
    #[error("OAuth credential store failed")]
    Store,
}

/// A synchronous store for one OAuth credential.
pub trait CredentialStore: Send + Sync {
    /// Loads the credential, if one is saved.
    ///
    /// # Errors
    /// Returns a store error when loading fails.
    fn load(&self) -> Result<Option<OAuthCredential>, CredentialError>;
    /// Saves the credential.
    ///
    /// # Errors
    /// Returns a store error when saving fails.
    fn save(&self, credential: &OAuthCredential) -> Result<(), CredentialError>;
    /// Deletes the credential.
    ///
    /// # Errors
    /// Returns a store error when clearing fails.
    fn clear(&self) -> Result<(), CredentialError>;
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CredentialWire {
    issuer: String,
    token_endpoint: String,
    revocation_endpoint: Option<String>,
    client_id: String,
    client_secret: Option<String>,
    access_token: String,
    refresh_token: Option<String>,
    expires_at_ms: i64,
    scope: Option<String>,
    resource: String,
}

impl OAuthCredential {
    /// Serializes the credential as bounded JSON bytes.
    ///
    /// # Errors
    /// Returns an error when a field is invalid or a secret is not text.
    pub fn to_bytes(&self) -> Result<Vec<u8>, CredentialError> {
        let wire = self.to_wire()?;
        serde_json::to_vec(&wire).map_err(|_| CredentialError::Invalid)
    }

    /// Parses and validates a credential JSON record.
    ///
    /// # Errors
    /// Returns an error when the JSON shape or any field is invalid.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CredentialError> {
        let wire: CredentialWire =
            serde_json::from_slice(bytes).map_err(|_| CredentialError::Invalid)?;
        validate_wire(&wire)?;
        Ok(Self {
            issuer: wire.issuer,
            token_endpoint: wire.token_endpoint,
            revocation_endpoint: wire.revocation_endpoint,
            client_id: wire.client_id,
            client_secret: wire.client_secret.map(|value| Secret::from_text(&value)),
            access_token: Secret::from_text(&wire.access_token),
            refresh_token: wire.refresh_token.map(|value| Secret::from_text(&value)),
            expires_at_ms: wire.expires_at_ms,
            scope: wire.scope,
            resource: wire.resource,
        })
    }

    /// Returns whether this access token expires within 60 seconds.
    #[must_use]
    pub fn needs_refresh(&self, now_ms: i64) -> bool {
        self.expires_at_ms <= now_ms.saturating_add(REFRESH_WINDOW_MS)
    }

    fn to_wire(&self) -> Result<CredentialWire, CredentialError> {
        let wire = CredentialWire {
            issuer: self.issuer.clone(),
            token_endpoint: self.token_endpoint.clone(),
            revocation_endpoint: self.revocation_endpoint.clone(),
            client_id: self.client_id.clone(),
            client_secret: expose_optional(self.client_secret.as_ref())?,
            access_token: expose(&self.access_token)?,
            refresh_token: expose_optional(self.refresh_token.as_ref())?,
            expires_at_ms: self.expires_at_ms,
            scope: self.scope.clone(),
            resource: self.resource.clone(),
        };
        validate_wire(&wire)?;
        Ok(wire)
    }
}

fn validate_wire(wire: &CredentialWire) -> Result<(), CredentialError> {
    bounded(&wire.issuer, MAX_URL_BYTES)?;
    valid_https_url(&wire.issuer)?;
    bounded(&wire.token_endpoint, MAX_URL_BYTES)?;
    valid_https_url(&wire.token_endpoint)?;
    if let Some(value) = &wire.revocation_endpoint {
        bounded(value, MAX_URL_BYTES)?;
        valid_https_url(value)?;
    }
    bounded_nonempty(&wire.client_id, MAX_CLIENT_ID_BYTES)?;
    if let Some(value) = &wire.client_secret {
        bounded_nonempty(value, MAX_SECRET_BYTES)?;
    }
    bounded_nonempty(&wire.access_token, MAX_SECRET_BYTES)?;
    if let Some(value) = &wire.refresh_token {
        bounded_nonempty(value, MAX_SECRET_BYTES)?;
    }
    if let Some(value) = &wire.scope {
        bounded(value, MAX_SCOPE_BYTES)?;
    }
    bounded(&wire.resource, MAX_URL_BYTES)?;
    valid_resource_url(&wire.resource)?;
    Ok(())
}

fn bounded(value: &str, max: usize) -> Result<(), CredentialError> {
    (value.len() <= max)
        .then_some(())
        .ok_or(CredentialError::Invalid)
}

fn bounded_nonempty(value: &str, max: usize) -> Result<(), CredentialError> {
    (!value.is_empty() && value.len() <= max)
        .then_some(())
        .ok_or(CredentialError::Invalid)
}

fn valid_https_url(value: &str) -> Result<(), CredentialError> {
    let url = Url::parse(value).map_err(|_| CredentialError::Invalid)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(CredentialError::Invalid);
    }
    Ok(())
}

fn valid_resource_url(value: &str) -> Result<(), CredentialError> {
    let url = Url::parse(value).map_err(|_| CredentialError::Invalid)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path().ends_with('/')
    {
        return Err(CredentialError::Invalid);
    }
    Ok(())
}

/// Returns the scheme, host, and explicit port of a URL.
#[must_use]
pub fn origin_for_url(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    let host = url.host_str()?;
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    let port = url
        .port()
        .map_or_else(String::new, |port| format!(":{port}"));
    Some(format!("{}://{host}{port}", url.scheme()))
}

fn expose(secret: &Secret) -> Result<String, CredentialError> {
    secret
        .expose_text()
        .map(str::to_owned)
        .map_err(|_| CredentialError::Secret)
}

fn expose_optional(secret: Option<&Secret>) -> Result<Option<String>, CredentialError> {
    secret.map(expose).transpose()
}
