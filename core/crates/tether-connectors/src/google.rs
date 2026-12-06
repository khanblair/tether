//! Google Workspace OAuth, Drive, and Sheets client.

#![allow(clippy::missing_errors_doc)]

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

#[path = "google_auth.rs"]
mod google_auth;
#[path = "google_drive.rs"]
mod google_drive;
#[path = "google_error.rs"]
mod google_error;
#[path = "google_http.rs"]
mod google_http;
#[path = "google_protocol.rs"]
pub(crate) mod google_protocol;

pub use google_error::GoogleError;
pub use google_http::{
    GoogleFuture, GoogleHttp, GoogleRequest, GoogleResponse, ReqwestGoogleHttp, validate_google_url,
};

use google_http::GoogleRequest as Request;
use google_protocol::{
    DEVICE_CODE_URL, FORM_CONTENT_TYPE, OAuthError, TOKEN_URL, USERINFO_URL, device_code_body,
    parse_device_code, parse_token, token_poll_body,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const TOKEN_MARGIN_SECONDS: u64 = 60;

pub(crate) type SleepFuture<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

pub(crate) trait GoogleClock: Send + Sync {
    fn now(&self) -> u64;
}

pub(crate) trait GoogleSleeper: Send + Sync {
    fn sleep(&self, duration: Duration) -> SleepFuture<'_>;
}

struct RealClock {
    started: Instant,
}
impl GoogleClock for RealClock {
    fn now(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
}

struct TokioSleeper;
impl GoogleSleeper for TokioSleeper {
    fn sleep(&self, duration: Duration) -> SleepFuture<'_> {
        Box::pin(tokio::time::sleep(duration))
    }
}

/// The OAuth device code shown to a person during sign-in.
pub struct DeviceCode {
    /// Short code entered on the Google sign-in page.
    pub user_code: String,
    /// Page where the code is entered.
    pub verification_url: String,
    /// Lifetime of the device code in seconds.
    pub expires_in: u64,
    /// Initial poll interval in seconds.
    pub interval: u64,
    #[allow(clippy::struct_field_names)]
    device_code: String,
    issued_at: u64,
}
#[allow(clippy::missing_fields_in_debug)]
impl fmt::Debug for DeviceCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeviceCode")
            .field("user_code", &self.user_code)
            .field("verification_url", &self.verification_url)
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .finish()
    }
}
/// The successful Google sign-in result.
pub struct SignIn {
    /// Account address returned by Google's userinfo endpoint.
    pub email: Option<String>,
    refresh_token: String,
}
#[allow(clippy::missing_fields_in_debug)]
impl fmt::Debug for SignIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SignIn")
            .field("email", &self.email)
            .finish()
    }
}
impl SignIn {
    /// Returns the refresh token for secure storage by the caller.
    #[must_use]
    pub fn refresh_token(&self) -> &str {
        &self.refresh_token
    }
}
/// The kind of Drive file created by the connector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum DriveKind {
    Doc,
    Sheet,
    Text,
}

/// Drive file metadata returned by the connector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveFile {
    /// Drive file id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// MIME type.
    pub mime_type: String,
    /// Reported byte size.
    pub size: u64,
    /// RFC 3339 modified time, when supplied by Drive.
    pub modified_time: Option<String>,
}

/// The result of creating or updating a Drive file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveWriteResult {
    /// Created or updated file id.
    pub id: String,
    /// Whether a Doc used the HTML upload fallback.
    pub used_html_fallback: bool,
}

/// Sheet rows and whether the 5,000-cell limit cut the response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetsReadResult {
    /// Rows returned by Sheets.
    pub rows: Vec<Vec<String>>,
    /// Whether cells beyond the 5,000-cell limit were removed.
    pub cut: bool,
}

/// A Google Workspace client.
pub struct GoogleClient {
    client_id: String,
    client_secret: String,
    http: Arc<dyn GoogleHttp>,
    clock: Arc<dyn GoogleClock>,
    sleeper: Arc<dyn GoogleSleeper>,
    state: Mutex<google_auth::ClientState>,
    refresh_lock: AsyncMutex<()>,
}

impl fmt::Debug for GoogleClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GoogleClient")
            .field("id", &"google")
            .finish()
    }
}

impl GoogleClient {
    /// Creates a client using Google's production endpoints.
    pub fn new(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
    ) -> Result<Self, GoogleError> {
        let client_id = client_id.into();
        let client_secret = client_secret.into();
        if client_id.is_empty() || client_secret.is_empty() {
            return Err(GoogleError::NotAvailable);
        }
        Self::build(
            client_id,
            client_secret,
            Arc::new(ReqwestGoogleHttp::new()?),
            Arc::new(RealClock {
                started: Instant::now(),
            }),
            Arc::new(TokioSleeper),
        )
    }

    #[cfg(test)]
    pub(crate) fn with_http_for_test(
        client_id: &str,
        client_secret: &str,
        http: Arc<dyn GoogleHttp>,
        clock: Arc<dyn GoogleClock>,
        sleeper: Arc<dyn GoogleSleeper>,
    ) -> Result<Self, GoogleError> {
        Self::build(client_id.into(), client_secret.into(), http, clock, sleeper)
    }

    fn build(
        client_id: String,
        client_secret: String,
        http: Arc<dyn GoogleHttp>,
        clock: Arc<dyn GoogleClock>,
        sleeper: Arc<dyn GoogleSleeper>,
    ) -> Result<Self, GoogleError> {
        if client_id.is_empty() || client_secret.is_empty() {
            return Err(GoogleError::NotAvailable);
        }
        Ok(Self {
            client_id,
            client_secret,
            http,
            clock,
            sleeper,
            state: Mutex::new(google_auth::ClientState {
                refresh_token: None,
                access: None,
            }),
            refresh_lock: AsyncMutex::new(()),
        })
    }

    /// Starts Google's device flow.
    pub async fn start_device_flow(&self) -> Result<DeviceCode, GoogleError> {
        let response = self
            .send(Request {
                method: "POST".into(),
                url: DEVICE_CODE_URL.into(),
                bearer: None,
                headers: Vec::new(),
                body: Some(device_code_body(&self.client_id)),
                content_type: Some(FORM_CONTENT_TYPE.into()),
                timeout: REQUEST_TIMEOUT,
            })
            .await?;
        self.success_response(response)
            .and_then(|response| parse_device_code(&response.body))
            .map(|reply| DeviceCode {
                user_code: reply.user_code,
                verification_url: reply.verification_url,
                expires_in: reply.expires_in,
                interval: reply.interval.max(5),
                device_code: reply.device_code,
                issued_at: self.clock.now(),
            })
    }

    /// Polls a device code until sign-in succeeds or ends.
    #[allow(clippy::excessive_nesting, clippy::semicolon_if_nothing_returned)]
    pub async fn poll_device_flow(
        &self,
        code: &DeviceCode,
        cancel: &CancellationToken,
    ) -> Result<SignIn, GoogleError> {
        let mut interval = code.interval.max(5);
        loop {
            self.check_poll_state(code, cancel)?;
            match self.poll_token(code, interval, cancel).await? {
                PollResult::Success(token) => return self.finish_sign_in(token, cancel).await,
                PollResult::Wait(next_interval) => {
                    self.wait_next(&mut interval, next_interval, cancel).await?
                }
                PollResult::Error(error) => return Err(error),
            }
        }
    }

    fn check_poll_state(
        &self,
        code: &DeviceCode,
        cancel: &CancellationToken,
    ) -> Result<(), GoogleError> {
        if cancel.is_cancelled() {
            return Err(GoogleError::Cancelled);
        }
        if self.clock.now().saturating_sub(code.issued_at) >= code.expires_in {
            return Err(GoogleError::SignInExpired);
        }
        Ok(())
    }

    async fn poll_token(
        &self,
        code: &DeviceCode,
        interval: u64,
        cancel: &CancellationToken,
    ) -> Result<PollResult, GoogleError> {
        let request = Request {
            method: "POST".into(),
            url: TOKEN_URL.into(),
            bearer: None,
            headers: Vec::new(),
            body: Some(token_poll_body(
                &self.client_id,
                &self.client_secret,
                &code.device_code,
            )),
            content_type: Some(FORM_CONTENT_TYPE.into()),
            timeout: REQUEST_TIMEOUT,
        };
        let response = self.send_cancelled(request, cancel).await?;
        Ok(match parse_token(&response.body) {
            Ok(token) => PollResult::Success(token),
            Err(OAuthError::Pending) => PollResult::Wait(interval),
            Err(OAuthError::SlowDown) => PollResult::Wait(interval.saturating_add(5)),
            Err(OAuthError::Denied) => PollResult::Error(GoogleError::SignInDenied),
            Err(OAuthError::Expired) => PollResult::Error(GoogleError::SignInExpired),
            Err(OAuthError::InvalidGrant | OAuthError::Other) => {
                PollResult::Error(google_auth::status_error(&response))
            }
        })
    }

    async fn wait_next(
        &self,
        interval: &mut u64,
        next: u64,
        cancel: &CancellationToken,
    ) -> Result<(), GoogleError> {
        *interval = next;
        self.wait_or_cancel(next, cancel).await
    }

    async fn finish_sign_in(
        &self,
        token: google_protocol::TokenReply,
        cancel: &CancellationToken,
    ) -> Result<SignIn, GoogleError> {
        let email = self.userinfo(&token.access_token, cancel).await;
        let refresh_token = token.refresh_token.ok_or_else(|| {
            GoogleError::Protocol("Google sign-in returned no refresh token".into())
        })?;
        self.set_refresh_token(refresh_token.clone());
        Ok(SignIn {
            email,
            refresh_token,
        })
    }

    async fn userinfo(&self, token: &str, cancel: &CancellationToken) -> Option<String> {
        let response = self
            .send_cancelled(
                Request {
                    method: "GET".into(),
                    url: USERINFO_URL.into(),
                    bearer: Some(token.into()),
                    headers: Vec::new(),
                    body: None,
                    content_type: None,
                    timeout: REQUEST_TIMEOUT,
                },
                cancel,
            )
            .await
            .ok()?;
        if response.status != 200 {
            return None;
        }
        serde_json::from_slice::<Value>(&response.body)
            .ok()?
            .get("email")?
            .as_str()
            .map(str::to_owned)
    }

    async fn wait_or_cancel(
        &self,
        seconds: u64,
        cancel: &CancellationToken,
    ) -> Result<(), GoogleError> {
        let wait = self.sleeper.sleep(Duration::from_secs(seconds));
        tokio::pin!(wait);
        tokio::select! { biased; () = cancel.cancelled() => Err(GoogleError::Cancelled), () = &mut wait => Ok(()) }
    }
}

enum PollResult {
    Success(google_protocol::TokenReply),
    Wait(u64),
    Error(GoogleError),
}
