use std::fmt;

use reqwest::Url;
use serde::Deserialize;
use thiserror::Error;

use super::challenge::BearerChallenge;
use super::http::{OAuthHttp, OAuthMethod, OAuthRequest};

const MAX_REQUESTS: usize = 8;

/// OAuth metadata discovered for one MCP resource.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Discovery {
    /// The canonical protected resource URL.
    pub resource: String,
    /// The login service issuer.
    pub issuer: String,
    /// The authorization endpoint.
    pub authorization_endpoint: String,
    /// The token endpoint.
    pub token_endpoint: String,
    /// The dynamic registration endpoint.
    pub registration_endpoint: Option<String>,
    /// The token revocation endpoint.
    pub revocation_endpoint: Option<String>,
    /// Scopes advertised by the login service.
    pub scopes: Option<Vec<String>>,
    /// Whether the redirect must contain `iss`.
    pub iss_parameter_supported: bool,
}

impl fmt::Debug for Discovery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Discovery")
            .field("resource", &"<set>")
            .field("issuer", &"<set>")
            .field("authorization_endpoint", &"<set>")
            .field("token_endpoint", &"<set>")
            .field(
                "registration_endpoint",
                &self.registration_endpoint.is_some(),
            )
            .field("revocation_endpoint", &self.revocation_endpoint.is_some())
            .field("scopes", &self.scopes.is_some())
            .field("iss_parameter_supported", &self.iss_parameter_supported)
            .finish()
    }
}

/// Errors from OAuth metadata discovery.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiscoveryError {
    /// The resource or metadata was invalid.
    #[error("OAuth metadata is invalid")]
    Invalid,
    /// The login service does not support the required PKCE method.
    #[error("the login service does not support PKCE S256")]
    PkceUnsupported,
    /// Discovery exceeded its request budget.
    #[error("OAuth discovery request limit reached")]
    RequestLimit,
}

/// Discovers protected-resource and authorization-server metadata.
#[allow(
    clippy::excessive_nesting,
    reason = "Discovery has bounded resource, issuer, and metadata fallback loops."
)]
pub(crate) async fn discover(
    http: &dyn OAuthHttp,
    server_url: &str,
    challenge: Option<&BearerChallenge>,
) -> Result<Discovery, DiscoveryError> {
    let resource = canonical_resource(server_url)?;
    let candidates = protected_candidates(&resource, challenge)?;
    let mut requests = 0;
    for metadata_url in candidates {
        let Some(metadata) = fetch_json(http, &metadata_url, &mut requests).await? else {
            continue;
        };
        let Some(metadata) = parse_json::<ProtectedMetadata>(metadata).ok() else {
            continue;
        };
        let Some(metadata_resource) = metadata.resource.as_deref() else {
            return Err(DiscoveryError::Invalid);
        };
        if canonical_resource(metadata_resource)? != resource {
            return Err(DiscoveryError::Invalid);
        }
        if metadata.authorization_servers.is_empty() {
            continue;
        }
        for issuer in metadata.authorization_servers {
            let discovery = login_discovery(http, &resource, &issuer, &mut requests).await?;
            if let Some(discovery) = discovery {
                return Ok(discovery);
            }
        }
    }
    Err(DiscoveryError::Invalid)
}

#[derive(Deserialize)]
struct ProtectedMetadata {
    resource: Option<String>,
    authorization_servers: Vec<String>,
}

#[derive(Deserialize)]
struct LoginMetadata {
    issuer: Option<String>,
    authorization_endpoint: Option<String>,
    token_endpoint: Option<String>,
    registration_endpoint: Option<String>,
    revocation_endpoint: Option<String>,
    scopes_supported: Option<Vec<String>>,
    code_challenge_methods_supported: Option<Vec<String>>,
    authorization_response_iss_parameter_supported: Option<bool>,
}

async fn login_discovery(
    http: &dyn OAuthHttp,
    resource: &str,
    issuer: &str,
    requests: &mut usize,
) -> Result<Option<Discovery>, DiscoveryError> {
    let issuer_url = valid_https_url(issuer)?;
    for metadata_url in login_candidates(&issuer_url) {
        let Some(value) = fetch_json(http, &metadata_url, requests).await? else {
            continue;
        };
        let Some(metadata) = parse_json::<LoginMetadata>(value).ok() else {
            continue;
        };
        if metadata.issuer.as_deref() != Some(issuer) {
            continue;
        }
        return Ok(Some(make_discovery(resource, issuer, metadata)?));
    }
    Ok(None)
}

fn make_discovery(
    resource: &str,
    issuer: &str,
    metadata: LoginMetadata,
) -> Result<Discovery, DiscoveryError> {
    let methods = metadata
        .code_challenge_methods_supported
        .ok_or(DiscoveryError::PkceUnsupported)?;
    if !methods.iter().any(|method| method == "S256") {
        return Err(DiscoveryError::PkceUnsupported);
    }
    let authorization_endpoint = required_endpoint(metadata.authorization_endpoint)?;
    let token_endpoint = required_endpoint(metadata.token_endpoint)?;
    let registration_endpoint = optional_endpoint(metadata.registration_endpoint)?;
    let revocation_endpoint = optional_endpoint(metadata.revocation_endpoint)?;
    Ok(Discovery {
        resource: resource.to_owned(),
        issuer: issuer.to_owned(),
        authorization_endpoint,
        token_endpoint,
        registration_endpoint,
        revocation_endpoint,
        scopes: metadata.scopes_supported,
        iss_parameter_supported: metadata
            .authorization_response_iss_parameter_supported
            .is_some_and(|value| value),
    })
}

fn protected_candidates(
    resource: &str,
    challenge: Option<&BearerChallenge>,
) -> Result<Vec<String>, DiscoveryError> {
    let parsed = valid_https_url(resource)?;
    let path = parsed.path().trim_end_matches('/');
    let mut with_path = parsed.clone();
    with_path.set_path(&format!("/.well-known/oauth-protected-resource{path}"));
    let mut root = parsed;
    root.set_path("/.well-known/oauth-protected-resource");
    let fallback = [with_path.into(), root.into()];
    let mut candidates = Vec::with_capacity(3);
    if let Some(url) = challenge.and_then(|challenge| challenge.resource_metadata.as_deref()) {
        valid_https_url(url)?;
        candidates.push(url.to_owned());
    }
    for candidate in fallback {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    Ok(candidates)
}

fn login_candidates(issuer: &Url) -> Vec<String> {
    let Some(origin) = super::credential::origin_for_url(issuer.as_str()) else {
        return Vec::new();
    };
    let path = issuer.path().trim_matches('/');
    if path.is_empty() {
        return vec![
            format!("{origin}/.well-known/oauth-authorization-server"),
            format!("{origin}/.well-known/openid-configuration"),
        ];
    }
    vec![
        format!("{origin}/.well-known/oauth-authorization-server/{path}"),
        format!("{origin}/.well-known/openid-configuration/{path}"),
        format!("{origin}/{path}/.well-known/openid-configuration"),
    ]
}

async fn fetch_json(
    http: &dyn OAuthHttp,
    url: &str,
    requests: &mut usize,
) -> Result<Option<serde_json::Value>, DiscoveryError> {
    if *requests >= MAX_REQUESTS {
        return Err(DiscoveryError::RequestLimit);
    }
    *requests += 1;
    let request = OAuthRequest {
        method: OAuthMethod::Get,
        url: url.to_owned(),
        headers: Vec::new(),
        form: Vec::new(),
        json: None,
    };
    let Ok(response) = http.send(request).await else {
        return Ok(None);
    };
    if response.status != 200 {
        return Ok(None);
    }
    serde_json::from_slice(&response.body)
        .map(Some)
        .map_err(|_| DiscoveryError::Invalid)
}

fn parse_json<T: for<'de> Deserialize<'de>>(value: serde_json::Value) -> Result<T, DiscoveryError> {
    serde_json::from_value(value).map_err(|_| DiscoveryError::Invalid)
}

pub(crate) fn canonical_resource(value: &str) -> Result<String, DiscoveryError> {
    let mut url = valid_https_url(value)?;
    url.set_query(None);
    url.set_fragment(None);
    let path = url.path().trim_end_matches('/').to_owned();
    let origin = super::credential::origin_for_url(url.as_str()).ok_or(DiscoveryError::Invalid)?;
    Ok(if path.is_empty() {
        origin
    } else {
        format!("{origin}{path}")
    })
}

fn valid_https_url(value: &str) -> Result<Url, DiscoveryError> {
    let url = Url::parse(value).map_err(|_| DiscoveryError::Invalid)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(DiscoveryError::Invalid);
    }
    Ok(url)
}

fn required_endpoint(value: Option<String>) -> Result<String, DiscoveryError> {
    let value = value.ok_or(DiscoveryError::Invalid)?;
    valid_https_url(&value)?;
    Ok(value)
}

fn optional_endpoint(value: Option<String>) -> Result<Option<String>, DiscoveryError> {
    value
        .map(|value| required_endpoint(Some(value)))
        .transpose()
}
