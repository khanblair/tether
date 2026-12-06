use thiserror::Error;

/// Errors returned by the Google Workspace connector.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum GoogleError {
    /// No refresh token is available.
    #[error("Google sign-in is not configured")]
    NotSignedIn,
    #[error("Google sign-in was denied")]
    SignInDenied,
    #[error("Google sign-in expired")]
    SignInExpired,
    #[error("Google credentials are no longer valid")]
    InvalidCredentials,
    #[error("Google rate limit reached, retry after {retry_after_ms} ms")]
    RateLimited { retry_after_ms: u64 },
    #[error("Google is offline")]
    Offline,
    #[error("Google file was not found")]
    NotFound,
    #[error("Google content is too large")]
    TooLarge,
    #[error("Google file id is invalid")]
    BadId,
    #[error("Google range is invalid")]
    BadRange,
    #[error("Google is not available in this build")]
    NotAvailable,
    #[error("Google request was cancelled")]
    Cancelled,
    #[error("Google protocol error: {0}")]
    Protocol(String),
}
