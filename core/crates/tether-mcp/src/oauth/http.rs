use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::Client;
use tether_providers::http_client;
use thiserror::Error;

const MAX_BODY_BYTES: usize = 64 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The HTTP method used by an OAuth request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OAuthMethod {
    /// GET.
    Get,
    /// POST.
    Post,
}

/// An OAuth HTTP request.
pub struct OAuthRequest {
    /// The request method.
    pub method: OAuthMethod,
    /// The request URL.
    pub url: String,
    /// Request headers.
    pub headers: Vec<(String, String)>,
    /// Form fields for a form POST.
    pub form: Vec<(String, String)>,
    /// JSON bytes for a JSON POST.
    pub json: Option<Vec<u8>>,
}

impl fmt::Debug for OAuthRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthRequest")
            .field("method", &self.method)
            .field("url", &"<redacted>")
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .field(
                "form_fields",
                &self.form.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            )
            .field("json_bytes", &self.json.as_ref().map(Vec::len))
            .finish()
    }
}

/// An OAuth HTTP response.
pub struct OAuthResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Response body bytes.
    pub body: Vec<u8>,
}

impl fmt::Debug for OAuthResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthResponse")
            .field("status", &self.status)
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Errors from the OAuth HTTP transport.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum OAuthHttpError {
    /// The URL or request fields were invalid.
    #[error("invalid OAuth request")]
    InvalidRequest,
    /// The request could not be completed.
    #[error("OAuth request failed")]
    Failed,
    /// The request exceeded its time limit.
    #[error("OAuth request timed out")]
    Timeout,
    /// The response body exceeded the local limit.
    #[error("OAuth response is too large")]
    TooLarge,
}

/// A boxed future returned by an OAuth HTTP implementation.
pub type OAuthFuture = Pin<Box<dyn Future<Output = Result<OAuthResponse, OAuthHttpError>> + Send>>;

/// The HTTP seam used by OAuth discovery and token operations.
pub trait OAuthHttp: Send + Sync {
    /// Sends one OAuth request.
    fn send(&self, request: OAuthRequest) -> OAuthFuture;
}

/// The production OAuth HTTP implementation.
pub struct ReqwestOAuthHttp {
    client: Client,
}

impl ReqwestOAuthHttp {
    /// Builds the shared HTTPS-only OAuth client.
    ///
    /// # Errors
    /// Returns an error when the shared HTTP client cannot be built.
    pub fn new() -> Result<Self, OAuthHttpError> {
        http_client()
            .map(|client| Self { client })
            .map_err(|_| OAuthHttpError::Failed)
    }
}

impl OAuthHttp for ReqwestOAuthHttp {
    fn send(&self, request: OAuthRequest) -> OAuthFuture {
        let validation = validate_request(&request);
        let client = self.client.clone();
        Box::pin(async move {
            validation?;
            tokio::time::timeout(REQUEST_TIMEOUT, send_request(client, request))
                .await
                .map_err(|_| OAuthHttpError::Timeout)?
        })
    }
}

fn validate_request(request: &OAuthRequest) -> Result<(), OAuthHttpError> {
    let url = reqwest::Url::parse(&request.url).map_err(|_| OAuthHttpError::InvalidRequest)?;
    if url.scheme() != "https" || url.host_str().is_none() || !url.username().is_empty() {
        return Err(OAuthHttpError::InvalidRequest);
    }
    if url.password().is_some() || url.fragment().is_some() {
        return Err(OAuthHttpError::InvalidRequest);
    }
    if !request.form.is_empty() && request.json.is_some() {
        return Err(OAuthHttpError::InvalidRequest);
    }
    Ok(())
}

async fn send_request(
    client: Client,
    request: OAuthRequest,
) -> Result<OAuthResponse, OAuthHttpError> {
    let mut builder = match request.method {
        OAuthMethod::Get => client.get(&request.url),
        OAuthMethod::Post => client.post(&request.url),
    };
    for (name, value) in request.headers {
        builder = builder.header(name, value);
    }
    if !request.form.is_empty() {
        builder = builder.form(&request.form);
    } else if let Some(json) = request.json {
        builder = builder
            .header("content-type", "application/json")
            .body(json);
    }
    let response = builder.send().await.map_err(|_| OAuthHttpError::Failed)?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.to_string(), value.to_owned()))
        })
        .collect();
    let body = read_body(response).await?;
    Ok(OAuthResponse {
        status,
        headers,
        body,
    })
}

async fn read_body(mut response: reqwest::Response) -> Result<Vec<u8>, OAuthHttpError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| OAuthHttpError::Failed)? {
        if body.len().saturating_add(chunk.len()) > MAX_BODY_BYTES {
            return Err(OAuthHttpError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
