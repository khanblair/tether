use serde_json::Value;
use tether_secrets::Secret;
use thiserror::Error;

use super::credential::OAuthCredential;
use super::discovery::Discovery;
use super::http::{OAuthHttp, OAuthMethod, OAuthRequest};

const MAX_TOKEN_BYTES: usize = 8 * 1024;
const MAX_EXPIRES_IN_F64: f64 = 2_592_000.0;
const DEFAULT_EXPIRES_IN: i64 = 60 * 60;

/// A successful token response.
#[derive(Debug)]
pub(crate) struct TokenSet {
    pub(crate) access_token: Secret,
    pub(crate) refresh_token: Option<Secret>,
    pub(crate) expires_in: i64,
    pub(crate) scope: Option<String>,
}

/// Errors from authorization-code exchange and refresh.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenError {
    /// The grant, client, or client authorization is no longer valid.
    #[error("OAuth grant is invalid")]
    InvalidGrant,
    /// The authorization service rejected the request.
    #[error("OAuth token request was rejected")]
    Rejected,
    /// The request failed transiently.
    #[error("OAuth token request failed temporarily")]
    Transient,
}

/// Exchanges an authorization code for tokens.
#[allow(
    clippy::too_many_arguments,
    reason = "The parameters mirror the OAuth code request."
)]
pub(crate) async fn exchange_code(
    http: &dyn OAuthHttp,
    discovery: &Discovery,
    client_id: &str,
    client_secret: Option<&Secret>,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<TokenSet, TokenError> {
    let mut form = vec![
        ("grant_type".to_owned(), "authorization_code".to_owned()),
        ("code".to_owned(), code.to_owned()),
        ("redirect_uri".to_owned(), redirect_uri.to_owned()),
        ("client_id".to_owned(), client_id.to_owned()),
        ("code_verifier".to_owned(), code_verifier.to_owned()),
        ("resource".to_owned(), discovery.resource.clone()),
    ];
    append_secret(&mut form, "client_secret", client_secret)?;
    send_token_request(http, &discovery.token_endpoint, form).await
}

/// Refreshes a stored OAuth credential.
pub(crate) async fn refresh(
    http: &dyn OAuthHttp,
    credential: &OAuthCredential,
) -> Result<TokenSet, TokenError> {
    let Some(refresh_token) = credential.refresh_token.as_ref() else {
        return Err(TokenError::Rejected);
    };
    let mut form = vec![
        ("grant_type".to_owned(), "refresh_token".to_owned()),
        ("refresh_token".to_owned(), expose(refresh_token)?),
        ("client_id".to_owned(), credential.client_id.clone()),
        ("resource".to_owned(), credential.resource.clone()),
    ];
    append_secret(
        &mut form,
        "client_secret",
        credential.client_secret.as_ref(),
    )?;
    send_token_request(http, &credential.token_endpoint, form).await
}

async fn send_token_request(
    http: &dyn OAuthHttp,
    endpoint: &str,
    form: Vec<(String, String)>,
) -> Result<TokenSet, TokenError> {
    let request = OAuthRequest {
        method: OAuthMethod::Post,
        url: endpoint.to_owned(),
        headers: vec![(
            "content-type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        )],
        form,
        json: None,
    };
    let Ok(response) = http.send(request).await else {
        return Err(TokenError::Transient);
    };
    if (500..600).contains(&response.status) {
        return Err(TokenError::Transient);
    }
    parse_response(response.status, &response.body)
}

fn parse_response(status: u16, body: &[u8]) -> Result<TokenSet, TokenError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| TokenError::Rejected)?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(
            if matches!(
                error,
                "invalid_grant" | "invalid_client" | "unauthorized_client"
            ) {
                TokenError::InvalidGrant
            } else {
                TokenError::Rejected
            },
        );
    }
    if !(200..300).contains(&status) {
        return Err(TokenError::Rejected);
    }
    let access_token = bounded_string(&value, "access_token")?;
    let token_type = bounded_string(&value, "token_type")?;
    if !token_type.eq_ignore_ascii_case("bearer") {
        return Err(TokenError::Rejected);
    }
    let expires_in = parse_expiry(&value)?;
    let refresh_token =
        optional_bounded_string(&value, "refresh_token")?.map(|value| Secret::from_text(&value));
    let scope = optional_bounded_string(&value, "scope")?;
    Ok(TokenSet {
        access_token: Secret::from_text(&access_token),
        refresh_token,
        expires_in,
        scope,
    })
}

fn parse_expiry(value: &Value) -> Result<i64, TokenError> {
    let Some(value) = value.get("expires_in") else {
        return Ok(DEFAULT_EXPIRES_IN);
    };
    let value = match value {
        Value::Number(number) => number.as_f64().ok_or(TokenError::Rejected)?,
        Value::String(value) => value.parse::<f64>().map_err(|_| TokenError::Rejected)?,
        _ => return Err(TokenError::Rejected),
    };
    if !value.is_finite() || value < 0.0 {
        return Err(TokenError::Rejected);
    }
    value
        .floor()
        .min(MAX_EXPIRES_IN_F64)
        .to_string()
        .parse::<i64>()
        .map_err(|_| TokenError::Rejected)
}

fn bounded_string(value: &Value, name: &str) -> Result<String, TokenError> {
    let value = value
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= MAX_TOKEN_BYTES)
        .ok_or(TokenError::Rejected)?;
    Ok(value.to_owned())
}

fn optional_bounded_string(value: &Value, name: &str) -> Result<Option<String>, TokenError> {
    let Some(value) = value.get(name) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let value = value.as_str().ok_or(TokenError::Rejected)?;
    if value.len() > MAX_TOKEN_BYTES {
        return Err(TokenError::Rejected);
    }
    Ok(Some(value.to_owned()))
}

fn append_secret(
    form: &mut Vec<(String, String)>,
    name: &str,
    secret: Option<&Secret>,
) -> Result<(), TokenError> {
    if let Some(secret) = secret {
        form.push((name.to_owned(), expose(secret)?));
    }
    Ok(())
}

fn expose(secret: &Secret) -> Result<String, TokenError> {
    secret
        .expose_text()
        .map(str::to_owned)
        .map_err(|_| TokenError::Rejected)
}
