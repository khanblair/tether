use std::fmt;

use reqwest::Url;
use thiserror::Error;

use super::discovery::Discovery;
use super::pkce::Pkce;

/// Errors from an authorization redirect.
#[derive(Clone, Copy, Error, PartialEq, Eq)]
pub(crate) enum AuthorizeError {
    /// The redirect state did not match.
    #[error("authorization state did not match")]
    StateMismatch,
    /// The redirect issuer did not match.
    #[error("authorization issuer did not match")]
    IssuerMismatch,
    /// The redirect omitted a required issuer.
    #[error("authorization issuer is missing")]
    MissingIssuer,
    /// The person denied authorization.
    #[error("authorization was denied")]
    Denied,
    /// The redirect omitted the authorization code.
    #[error("authorization code is missing")]
    MissingCode,
    /// The redirect repeated a protected parameter.
    #[error("authorization parameter was repeated")]
    DuplicateParameter,
    /// The redirect query was malformed.
    #[error("authorization redirect is invalid")]
    InvalidQuery,
    /// The authorization endpoint was invalid.
    #[error("authorization endpoint is invalid")]
    InvalidEndpoint,
}

impl fmt::Debug for AuthorizeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_ref())
    }
}

impl AsRef<str> for AuthorizeError {
    fn as_ref(&self) -> &str {
        match self {
            Self::StateMismatch => "StateMismatch",
            Self::IssuerMismatch => "IssuerMismatch",
            Self::MissingIssuer => "MissingIssuer",
            Self::Denied => "Denied",
            Self::MissingCode => "MissingCode",
            Self::DuplicateParameter => "DuplicateParameter",
            Self::InvalidQuery => "InvalidQuery",
            Self::InvalidEndpoint => "InvalidEndpoint",
        }
    }
}

/// Builds the OAuth authorization URL.
#[allow(
    clippy::too_many_arguments,
    reason = "The parameters mirror the OAuth authorization request."
)]
pub(crate) fn build_authorization_url(
    discovery: &Discovery,
    client_id: &str,
    redirect_uri: &str,
    pkce: &Pkce,
    state: &str,
    scope: Option<&str>,
) -> Result<String, AuthorizeError> {
    let mut url = Url::parse(&discovery.authorization_endpoint)
        .map_err(|_| AuthorizeError::InvalidEndpoint)?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("response_type", "code");
        query.append_pair("client_id", client_id);
        query.append_pair("redirect_uri", redirect_uri);
        query.append_pair("code_challenge", pkce.challenge());
        query.append_pair("code_challenge_method", "S256");
        query.append_pair("state", state);
        query.append_pair("resource", &discovery.resource);
        if let Some(scope) = scope {
            query.append_pair("scope", scope);
        }
    }
    Ok(url.into())
}

/// Validates a browser redirect and returns its authorization code.
pub(crate) fn validate_redirect(
    query: &str,
    expected_state: &str,
    issuer: &str,
    iss_required: bool,
) -> Result<String, AuthorizeError> {
    let values = parse_query(query)?;
    let state = unique_value(&values, "state")?;
    if state != Some(expected_state) {
        return Err(AuthorizeError::StateMismatch);
    }
    if values.iter().any(|(name, _)| name == "error") {
        return Err(AuthorizeError::Denied);
    }
    let iss = unique_value(&values, "iss")?;
    if iss_required && iss.is_none() {
        return Err(AuthorizeError::MissingIssuer);
    }
    if let Some(iss) = iss
        && iss != issuer
    {
        return Err(AuthorizeError::IssuerMismatch);
    }
    unique_value(&values, "code")?
        .map(str::to_owned)
        .ok_or(AuthorizeError::MissingCode)
}

pub(crate) fn has_exact_state(query: &str, expected_state: &str) -> bool {
    parse_query(query)
        .is_ok_and(|values| unique_value(&values, "state").ok().flatten() == Some(expected_state))
}

fn parse_query(query: &str) -> Result<Vec<(String, String)>, AuthorizeError> {
    let query = query.strip_prefix('?').map_or(query, |query| query);
    let url = Url::parse(&format!("https://redirect.invalid/?{query}"))
        .map_err(|_| AuthorizeError::InvalidQuery)?;
    Ok(url
        .query_pairs()
        .map(|(name, value)| (name.into(), value.into()))
        .collect())
}

fn unique_value<'a>(
    values: &'a [(String, String)],
    name: &str,
) -> Result<Option<&'a str>, AuthorizeError> {
    let found: Vec<_> = values
        .iter()
        .filter(|(candidate, _)| candidate == name)
        .map(|(_, value)| value.as_str())
        .collect();
    match found.as_slice() {
        [] => Ok(None),
        [value] => Ok(Some(value)),
        _ => Err(AuthorizeError::DuplicateParameter),
    }
}
