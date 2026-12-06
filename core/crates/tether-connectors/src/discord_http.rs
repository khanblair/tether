use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::Client;
use reqwest::redirect::Policy;

use crate::connector::ConnectorError;

pub(super) const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = "DiscordBot (https://github.com/khanblair/tether, 1.0)";

/// A Discord REST response.
#[derive(Clone, Debug)]
pub struct DiscordReply {
    /// HTTP status code.
    pub status: u16,
    /// Response body bytes.
    pub body: Vec<u8>,
}

/// An error raised by the Discord HTTP layer.
#[derive(Debug)]
pub struct DiscordHttpError {
    _message: String,
}

impl DiscordHttpError {
    /// Creates an HTTP layer error for a test seam or transport adapter.
    #[must_use]
    pub fn new(message: &str) -> Self {
        Self {
            _message: message.to_owned(),
        }
    }
}

/// A boxed future returned by [`DiscordHttp`].
pub type DiscordHttpFuture<'a> =
    Pin<Box<dyn Future<Output = Result<DiscordReply, DiscordHttpError>> + Send + 'a>>;

/// The REST seam used by the Discord connector.
pub trait DiscordHttp: Send + Sync {
    /// Sends one REST request with an optional JSON body.
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> DiscordHttpFuture<'_>;
}

pub(super) struct ReqwestDiscordHttp {
    client: Client,
    base_url: String,
    token: String,
}

impl ReqwestDiscordHttp {
    pub(super) fn new(token: String, base_url: &str) -> Result<Self, ConnectorError> {
        validate_base_url(base_url)?;
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|_| ConnectorError::Protocol("could not create Discord HTTP client".into()))?;
        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token,
        })
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

impl DiscordHttp for ReqwestDiscordHttp {
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> DiscordHttpFuture<'_> {
        let client = self.client.clone();
        let url = self.endpoint(path);
        let token = self.token.clone();
        let method = method.to_owned();
        Box::pin(async move {
            let method = reqwest::Method::from_bytes(method.as_bytes())
                .map_err(|error| DiscordHttpError::new(&error.to_string()))?;
            let mut request = client
                .request(method, url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .timeout(timeout);
            let mut authorization = reqwest::header::HeaderValue::from_str(&format!("Bot {token}"))
                .map_err(|error| DiscordHttpError::new(&error.to_string()))?;
            authorization.set_sensitive(true);
            request = request.header(reqwest::header::AUTHORIZATION, authorization);
            request = request.body(body.unwrap_or_default());
            let response = request
                .send()
                .await
                .map_err(|error| DiscordHttpError::new(&error.without_url().to_string()))?;
            let status = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|error| DiscordHttpError::new(&error.without_url().to_string()))?;
            Ok(DiscordReply {
                status,
                body: body.to_vec(),
            })
        })
    }
}

pub(super) fn validate_base_url(base_url: &str) -> Result<(), ConnectorError> {
    let url = reqwest::Url::parse(base_url)
        .map_err(|_| ConnectorError::Protocol("Discord base URL is invalid".into()))?;
    if url.scheme() != "https" {
        return Err(ConnectorError::Protocol(
            "Discord base URL must use HTTPS".into(),
        ));
    }
    Ok(())
}
