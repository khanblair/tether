use std::time::Duration;

use super::authorize::AuthorizeError;
use super::credential::OAuthCredential;
use super::discovery::DiscoveryError;
use super::flow::OAuthError;
use super::http::{OAuthHttp, OAuthMethod, OAuthRequest};
use super::listener::ListenerError;
use super::pkce::PkceError;
use super::registration::RegistrationError;

pub(super) async fn revoke(http: &dyn OAuthHttp, credential: &OAuthCredential) {
    let Some(request) = revocation_request(credential) else {
        return;
    };
    drop(tokio::time::timeout(Duration::from_secs(30), http.send(request)).await);
}

fn revocation_request(credential: &OAuthCredential) -> Option<OAuthRequest> {
    let endpoint = credential.revocation_endpoint.as_deref()?;
    let url = reqwest::Url::parse(endpoint).ok()?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return None;
    }
    let (token, hint) = credential
        .refresh_token
        .as_ref()
        .and_then(|token| {
            token
                .expose_text()
                .ok()
                .map(|value| (value, "refresh_token"))
        })
        .or_else(|| {
            credential
                .access_token
                .expose_text()
                .ok()
                .map(|value| (value, "access_token"))
        })
        .unwrap_or(("", "access_token"));
    let mut form = vec![
        ("token".to_owned(), token.to_owned()),
        ("token_type_hint".to_owned(), hint.to_owned()),
        ("client_id".to_owned(), credential.client_id.clone()),
    ];
    if let Some(secret) = credential
        .client_secret
        .as_ref()
        .and_then(|value| value.expose_text().ok())
    {
        form.push(("client_secret".to_owned(), secret.to_owned()));
    }
    Some(OAuthRequest {
        method: OAuthMethod::Post,
        url: endpoint.to_owned(),
        headers: vec![(
            "content-type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        )],
        form,
        json: None,
    })
}

pub(super) fn map_discovery(error: DiscoveryError) -> OAuthError {
    match error {
        DiscoveryError::Invalid
        | DiscoveryError::RequestLimit
        | DiscoveryError::PkceUnsupported => OAuthError::Discovery,
    }
}
pub(super) fn map_registration(error: RegistrationError) -> OAuthError {
    match error {
        RegistrationError::Rejected | RegistrationError::Invalid => OAuthError::Registration,
    }
}
pub(super) fn map_pkce(error: PkceError) -> OAuthError {
    match error {
        PkceError::Randomness => OAuthError::Invalid,
    }
}
pub(super) fn map_listener(error: ListenerError) -> OAuthError {
    match error {
        ListenerError::Timeout => OAuthError::Timeout,
        ListenerError::Cancelled => OAuthError::Cancelled,
        ListenerError::Io | ListenerError::TooManyConnections => OAuthError::Invalid,
    }
}
pub(super) fn map_authorize(error: AuthorizeError) -> OAuthError {
    match error {
        AuthorizeError::Denied => OAuthError::Denied,
        AuthorizeError::StateMismatch
        | AuthorizeError::IssuerMismatch
        | AuthorizeError::MissingIssuer
        | AuthorizeError::MissingCode
        | AuthorizeError::DuplicateParameter
        | AuthorizeError::InvalidQuery
        | AuthorizeError::InvalidEndpoint => OAuthError::Invalid,
    }
}
