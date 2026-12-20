use std::fmt;

use serde_json::Value;
use tether_secrets::Secret;
use thiserror::Error;

use super::discovery::Discovery;
use super::http::{OAuthHttp, OAuthMethod, OAuthRequest};

const MAX_CLIENT_ID_BYTES: usize = 512;
const MAX_CLIENT_SECRET_BYTES: usize = 8 * 1024;

/// A client returned by dynamic registration.
pub(crate) struct RegisteredClient {
    /// The client identifier.
    pub client_id: String,
    /// The optional client secret.
    pub client_secret: Option<Secret>,
}

impl fmt::Debug for RegisteredClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RegisteredClient")
            .field("client_id", &"<redacted>")
            .field("client_secret", &self.client_secret.is_some())
            .finish()
    }
}

/// Errors from dynamic client registration.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegistrationError {
    /// Registration was not offered or was rejected.
    #[error("OAuth client registration failed")]
    Rejected,
    /// The registration response was too large or malformed.
    #[error("OAuth client registration response is invalid")]
    Invalid,
}

/// Registers Tether with an OAuth login service.
pub(crate) async fn register(
    http: &dyn OAuthHttp,
    discovery: &Discovery,
    redirect_uri: &str,
) -> Result<RegisteredClient, RegistrationError> {
    let endpoint = discovery
        .registration_endpoint
        .as_deref()
        .ok_or(RegistrationError::Rejected)?;
    let body = serde_json::to_vec(&serde_json::json!({
        "client_name": "Tether",
        "redirect_uris": [redirect_uri],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "application_type": "native"
    }))
    .map_err(|_| RegistrationError::Invalid)?;
    let request = OAuthRequest {
        method: OAuthMethod::Post,
        url: endpoint.to_owned(),
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        form: Vec::new(),
        json: Some(body),
    };
    let response = http
        .send(request)
        .await
        .map_err(|_| RegistrationError::Rejected)?;
    if response.status != 200 && response.status != 201 {
        return Err(RegistrationError::Rejected);
    }
    parse_client(&response.body)
}

fn parse_client(body: &[u8]) -> Result<RegisteredClient, RegistrationError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| RegistrationError::Invalid)?;
    let client_id = value
        .get("client_id")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= MAX_CLIENT_ID_BYTES)
        .ok_or(RegistrationError::Invalid)?
        .to_owned();
    let client_secret = match value.get("client_secret") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let secret = value.as_str().ok_or(RegistrationError::Invalid)?;
            if secret.len() > MAX_CLIENT_SECRET_BYTES {
                return Err(RegistrationError::Invalid);
            }
            Some(Secret::from_text(secret))
        }
    };
    Ok(RegisteredClient {
        client_id,
        client_secret,
    })
}
