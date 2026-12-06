/// The device code shown during Google sign-in.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DeviceCodeView {
    pub user_code: String,
    pub verification_url: String,
    pub expires_in_seconds: u64,
}

/// The account returned after Google sign-in.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct GoogleAccountView {
    pub account: Option<String>,
}

/// The local Google sign-in state.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct GoogleStatusView {
    pub available: bool,
    pub signed_in: bool,
    pub account: Option<String>,
}

/// A Google runtime operation failed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, uniffi::Error)]
pub enum GoogleRuntimeError {
    #[error("Google is not available")]
    NotAvailable,
    #[error("Google sign-in is required")]
    NotSignedIn,
    #[error("Google sign-in was denied")]
    SignInDenied,
    #[error("Google sign-in expired")]
    SignInExpired,
    #[error("Google operation was cancelled")]
    Cancelled,
    #[error("Google network is unavailable")]
    NoNetwork,
    #[error("Google is rate limited")]
    RateLimited,
    #[error("Google operation failed")]
    Other,
}
