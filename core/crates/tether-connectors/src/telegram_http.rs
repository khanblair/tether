use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::Client;
use reqwest::redirect::Policy;

use crate::connector::ConnectorError;

pub(super) const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// A Telegram HTTP response.
#[derive(Clone, Debug)]
pub struct TelegramReply {
    /// HTTP status code.
    pub status: u16,
    /// Response body bytes.
    pub body: Vec<u8>,
}

/// An error raised by the HTTP layer.
#[derive(Debug)]
pub struct TelegramHttpError {
    pub(super) message: String,
}

impl TelegramHttpError {
    /// Creates an HTTP layer error.
    #[must_use]
    pub fn new(message: &str) -> Self {
        Self {
            message: message.to_owned(),
        }
    }
}

/// A boxed future returned by [`TelegramHttp`].
pub type TelegramHttpFuture<'a> =
    Pin<Box<dyn Future<Output = Result<TelegramReply, TelegramHttpError>> + Send + 'a>>;

/// The HTTP seam used by the Telegram connector.
pub trait TelegramHttp: Send + Sync {
    /// Posts one JSON body to a Bot API method.
    fn post_json(&self, method: &str, body: Vec<u8>, timeout: Duration) -> TelegramHttpFuture<'_>;
}

pub(super) struct ReqwestTelegramHttp {
    client: Client,
    base_url: String,
    token: String,
}

impl ReqwestTelegramHttp {
    pub(super) fn new(token: String, base_url: &str) -> Result<Self, ConnectorError> {
        validate_base_url(base_url)?;
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|_| {
                ConnectorError::Protocol("could not create Telegram HTTP client".into())
            })?;
        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token,
        })
    }

    fn endpoint(&self, method: &str) -> String {
        format!("{}/bot{}/{}", self.base_url, self.token, method)
    }
}

impl TelegramHttp for ReqwestTelegramHttp {
    fn post_json(&self, method: &str, body: Vec<u8>, timeout: Duration) -> TelegramHttpFuture<'_> {
        let client = self.client.clone();
        let url = self.endpoint(method);
        Box::pin(async move {
            let response = client
                .post(url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body)
                .timeout(timeout)
                .send()
                .await
                .map_err(|error| TelegramHttpError {
                    message: error.without_url().to_string(),
                })?;
            let status = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|error| TelegramHttpError {
                    message: error.without_url().to_string(),
                })?
                .to_vec();
            Ok(TelegramReply { status, body })
        })
    }
}

pub(super) fn validate_base_url(base_url: &str) -> Result<(), ConnectorError> {
    if !base_url.starts_with("https://") {
        return Err(ConnectorError::Protocol(
            "Telegram base URL must use HTTPS".into(),
        ));
    }
    Ok(())
}
