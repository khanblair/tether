#![allow(clippy::missing_errors_doc)]

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::Client;
use reqwest::redirect::Policy;

use super::google_error::GoogleError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RESPONSE_BODY_BYTES: usize = 12 * 1024 * 1024;

/// One request made by the Google connector.
#[derive(Clone)]
#[allow(missing_docs)]
pub struct GoogleRequest {
    pub method: String,
    pub url: String,
    pub bearer: Option<String>,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub content_type: Option<String>,
    pub timeout: Duration,
}

impl std::fmt::Debug for GoogleRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GoogleRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("bearer", &self.bearer.as_ref().map(|_| "[redacted]"))
            .field("headers", &self.headers)
            .field("body", &self.body.as_ref().map(Vec::len))
            .field("content_type", &self.content_type)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// One response returned by the Google connector transport.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct GoogleResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after_seconds: Option<u64>,
}

/// A boxed future returned by [`GoogleHttp`].
pub type GoogleFuture<'a> =
    Pin<Box<dyn Future<Output = Result<GoogleResponse, GoogleError>> + Send + 'a>>;

/// The HTTP seam used by the Google connector.
pub trait GoogleHttp: Send + Sync {
    #[allow(missing_docs)]
    fn request(&self, request: GoogleRequest) -> GoogleFuture<'_>;
}

/// The production Google HTTP implementation.
pub struct ReqwestGoogleHttp {
    client: Client,
}

impl ReqwestGoogleHttp {
    /// Creates a client with the Google transport restrictions.
    pub fn new() -> Result<Self, GoogleError> {
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|_| GoogleError::Protocol("could not create Google HTTP client".into()))?;
        Ok(Self { client })
    }
}

impl GoogleHttp for ReqwestGoogleHttp {
    fn request(&self, request: GoogleRequest) -> GoogleFuture<'_> {
        let client = self.client.clone();
        Box::pin(async move {
            let builder = build_request(&client, request)?;
            let response = send_request(builder).await?;
            let retry_after_seconds = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            let status = response.status().as_u16();
            let body = response_body(response).await?;
            Ok(GoogleResponse {
                status,
                body,
                retry_after_seconds,
            })
        })
    }
}

fn build_request(
    client: &Client,
    request: GoogleRequest,
) -> Result<reqwest::RequestBuilder, GoogleError> {
    validate_google_url(&request.url)?;
    let method = reqwest::Method::from_bytes(request.method.as_bytes())
        .map_err(|_| GoogleError::Protocol("Google request method is invalid".into()))?;
    let mut builder = client
        .request(method, &request.url)
        .timeout(request.timeout);
    for (name, value) in request.headers {
        builder = add_header(builder, &name, &value)?;
    }
    if let Some(content_type) = request.content_type {
        builder = builder.header(reqwest::header::CONTENT_TYPE, content_type);
    }
    if let Some(bearer) = request.bearer {
        let mut value = reqwest::header::HeaderValue::from_str(&format!("Bearer {bearer}"))
            .map_err(|_| GoogleError::Protocol("Google bearer value is invalid".into()))?;
        value.set_sensitive(true);
        builder = builder.header(reqwest::header::AUTHORIZATION, value);
    }
    if let Some(body) = request.body {
        builder = builder.body(body);
    }
    Ok(builder)
}

async fn send_request(builder: reqwest::RequestBuilder) -> Result<reqwest::Response, GoogleError> {
    builder.send().await.map_err(transport_error)
}

async fn response_body(mut response: reqwest::Response) -> Result<Vec<u8>, GoogleError> {
    let declared_length = response.content_length();
    check_response_body_limit(declared_length, 0)?;
    let mut body = Vec::new();
    let mut received: usize = 0;
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        received = received
            .checked_add(chunk.len())
            .ok_or(GoogleError::TooLarge)?;
        check_response_body_limit(declared_length, received)?;
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn check_response_body_limit(
    declared_length: Option<u64>,
    running_total: usize,
) -> Result<(), GoogleError> {
    if declared_length.is_some_and(|length| length > MAX_RESPONSE_BODY_BYTES as u64)
        || running_total > MAX_RESPONSE_BODY_BYTES
    {
        return Err(GoogleError::TooLarge);
    }
    Ok(())
}

fn transport_error(_error: reqwest::Error) -> GoogleError {
    // The error text is never passed on because it can hold the URL.
    GoogleError::Offline
}

fn add_header(
    builder: reqwest::RequestBuilder,
    name: &str,
    value: &str,
) -> Result<reqwest::RequestBuilder, GoogleError> {
    let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
        .map_err(|_| GoogleError::Protocol("Google request header is invalid".into()))?;
    let value = reqwest::header::HeaderValue::from_str(value)
        .map_err(|_| GoogleError::Protocol("Google request header is invalid".into()))?;
    Ok(builder.header(name, value))
}

/// Checks a URL before it is handed to the HTTP client.
pub fn validate_google_url(url: &str) -> Result<(), GoogleError> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| GoogleError::Protocol("Google URL is invalid".into()))?;
    let valid_host = matches!(
        parsed.host_str(),
        Some(
            "accounts.google.com"
                | "oauth2.googleapis.com"
                | "openidconnect.googleapis.com"
                | "www.googleapis.com"
                | "sheets.googleapis.com"
        )
    );
    if parsed.scheme() != "https" {
        return Err(GoogleError::Protocol("Google URL must use HTTPS".into()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(GoogleError::Protocol(
            "Google URL must not contain userinfo".into(),
        ));
    }
    if !valid_host {
        return Err(GoogleError::Protocol(
            "Google URL host is not allowed".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_RESPONSE_BODY_BYTES, check_response_body_limit};
    use crate::google::GoogleError;

    #[test]
    fn the_response_body_limit_is_twelve_mebibytes() {
        assert_eq!(MAX_RESPONSE_BODY_BYTES, 12 * 1024 * 1024);
    }

    #[test]
    fn response_body_limit_allows_exact_size_and_rejects_declared_or_received_overflow() {
        assert!(
            check_response_body_limit(
                Some(MAX_RESPONSE_BODY_BYTES as u64),
                MAX_RESPONSE_BODY_BYTES
            )
            .is_ok()
        );
        assert_eq!(
            check_response_body_limit(Some(MAX_RESPONSE_BODY_BYTES as u64 + 1), 0),
            Err(GoogleError::TooLarge)
        );
        assert_eq!(
            check_response_body_limit(None, MAX_RESPONSE_BODY_BYTES + 1),
            Err(GoogleError::TooLarge)
        );
    }
}
