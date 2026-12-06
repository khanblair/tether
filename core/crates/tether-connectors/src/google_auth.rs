#![allow(clippy::missing_errors_doc)]

use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::google_protocol::{
    FORM_CONTENT_TYPE, OAuthError, REVOKE_URL, TOKEN_URL, parse_token, refresh_body, revoke_body,
};
use super::{
    GoogleClient, GoogleError, GoogleResponse, REQUEST_TIMEOUT, Request, TOKEN_MARGIN_SECONDS,
};

#[derive(Clone)]
pub(super) struct CachedAccess {
    pub(super) token: String,
    pub(super) expires_at: u64,
}

pub(super) struct ClientState {
    pub(super) refresh_token: Option<String>,
    pub(super) access: Option<CachedAccess>,
}

impl GoogleClient {
    /// Stores a refresh token and drops the cached access token.
    pub fn set_refresh_token(&self, refresh_token: String) {
        let mut state = self.state();
        state.refresh_token = Some(refresh_token);
        state.access = None;
    }

    /// Clears all local Google state.
    pub fn clear(&self) {
        let mut state = self.state();
        state.refresh_token = None;
        state.access = None;
    }

    /// Returns a cached access token or refreshes it.
    pub async fn access_token(&self, cancel: &CancellationToken) -> Result<String, GoogleError> {
        if let Some(token) = self.cached_access() {
            return Ok(token);
        }
        let _guard = self.refresh_lock.lock().await;
        if let Some(token) = self.cached_access() {
            return Ok(token);
        }
        self.refresh_access_locked(cancel).await
    }

    async fn refresh_access_locked(
        &self,
        cancel: &CancellationToken,
    ) -> Result<String, GoogleError> {
        let refresh_token = self
            .state()
            .refresh_token
            .clone()
            .ok_or(GoogleError::NotSignedIn)?;
        let response = self
            .send_cancelled(
                Request {
                    method: "POST".into(),
                    url: TOKEN_URL.into(),
                    bearer: None,
                    headers: Vec::new(),
                    body: Some(refresh_body(
                        &self.client_id,
                        &self.client_secret,
                        &refresh_token,
                    )),
                    content_type: Some(FORM_CONTENT_TYPE.into()),
                    timeout: REQUEST_TIMEOUT,
                },
                cancel,
            )
            .await?;
        if response.status == 401 {
            self.clear();
            return Err(GoogleError::InvalidCredentials);
        }
        match parse_token(&response.body) {
            Ok(token) => Ok(self.store_access(token)),
            Err(OAuthError::InvalidGrant) => {
                self.clear();
                Err(GoogleError::InvalidCredentials)
            }
            Err(_) => Err(status_error(&response)),
        }
    }

    fn store_access(&self, token: super::google_protocol::TokenReply) -> String {
        let value = token.access_token.clone();
        let mut state = self.state();
        state.access = Some(CachedAccess {
            token: value.clone(),
            expires_at: self.clock.now().saturating_add(token.expires_in),
        });
        if let Some(new_refresh) = token.refresh_token.filter(|value| !value.is_empty()) {
            state.refresh_token = Some(new_refresh);
        }
        value
    }

    fn cached_access(&self) -> Option<String> {
        let state = self.state();
        state
            .access
            .as_ref()
            .filter(|access| {
                access.expires_at > self.clock.now().saturating_add(TOKEN_MARGIN_SECONDS)
            })
            .map(|access| access.token.clone())
    }

    fn clear_access(&self) {
        self.state().access = None;
    }

    /// Revokes the refresh token and clears local state in every outcome.
    pub async fn revoke(&self, cancel: &CancellationToken) -> bool {
        let token = self.state().refresh_token.clone();
        let Some(token) = token else {
            self.clear();
            return false;
        };
        let result = self
            .send_cancelled(
                Request {
                    method: "POST".into(),
                    url: REVOKE_URL.into(),
                    bearer: None,
                    headers: Vec::new(),
                    body: Some(revoke_body(&token)),
                    content_type: Some(FORM_CONTENT_TYPE.into()),
                    timeout: REQUEST_TIMEOUT,
                },
                cancel,
            )
            .await;
        self.clear();
        result.is_ok_and(|response| (200..300).contains(&response.status))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, ClientState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) async fn send(&self, request: Request) -> Result<GoogleResponse, GoogleError> {
        self.http.request(request).await
    }

    pub(super) async fn send_cancelled(
        &self,
        request: Request,
        cancel: &CancellationToken,
    ) -> Result<GoogleResponse, GoogleError> {
        if cancel.is_cancelled() {
            return Err(GoogleError::Cancelled);
        }
        let request = self.send(request);
        tokio::pin!(request);
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(GoogleError::Cancelled),
            response = &mut request => response,
        }
    }

    pub(super) async fn authorized(
        &self,
        request: Request,
        cancel: &CancellationToken,
    ) -> Result<GoogleResponse, GoogleError> {
        self.success_response(self.authorized_raw(request, cancel).await?)
    }

    pub(super) async fn authorized_raw(
        &self,
        mut request: Request,
        cancel: &CancellationToken,
    ) -> Result<GoogleResponse, GoogleError> {
        request.bearer = Some(self.access_token(cancel).await?);
        let response = self.send_cancelled(request.clone(), cancel).await?;
        if response.status != 401 {
            return Ok(response);
        }
        self.clear_access();
        request.bearer = Some(self.access_token(cancel).await?);
        self.send_cancelled(request, cancel).await
    }

    #[allow(clippy::unused_self)]
    pub(super) fn success_response(
        &self,
        response: GoogleResponse,
    ) -> Result<GoogleResponse, GoogleError> {
        match response.status {
            200..=299 => Ok(response),
            _ => Err(status_error(&response)),
        }
    }

    #[allow(clippy::unused_self, clippy::needless_pass_by_value)]
    pub(super) fn json_success(
        &self,
        response: GoogleResponse,
        message: &str,
    ) -> Result<Value, GoogleError> {
        serde_json::from_slice(&response.body).map_err(|_| GoogleError::Protocol(message.into()))
    }
}

pub(super) fn status_error(response: &GoogleResponse) -> GoogleError {
    match response.status {
        401 => GoogleError::InvalidCredentials,
        403 | 429 if rate_limited(response) => rate_limit(response),
        404 => GoogleError::NotFound,
        500..=599 => GoogleError::Offline,
        _ => GoogleError::Protocol("Google response was not successful".into()),
    }
}

fn rate_limited(response: &GoogleResponse) -> bool {
    if response.status == 429 {
        return true;
    }
    serde_json::from_slice::<Value>(&response.body)
        .ok()
        .and_then(|value| value["error"]["errors"].as_array().cloned())
        .is_some_and(|errors| {
            errors.iter().any(|error| {
                matches!(
                    error["reason"].as_str(),
                    Some("rateLimitExceeded" | "userRateLimitExceeded" | "dailyLimitExceeded")
                )
            })
        })
}

fn rate_limit(response: &GoogleResponse) -> GoogleError {
    GoogleError::RateLimited {
        retry_after_ms: response
            .retry_after_seconds
            .unwrap_or(1)
            .saturating_mul(1_000),
    }
}
