//! UniFFI runtime for Google Workspace sign-in.

use std::sync::{Arc, Mutex, MutexGuard};

use tether_connectors::{DeviceCode, GoogleClient, GoogleError, SignIn};
use tether_secrets::{Redactor, Secret};
use tokio_util::sync::CancellationToken;

use crate::logging::vault_redactor;
use crate::{SecretVault, google_views};
pub use google_views::{DeviceCodeView, GoogleAccountView, GoogleRuntimeError, GoogleStatusView};

const REFRESH_REFERENCE: &str = "connector-google-refresh";
const ACCOUNT_REFERENCE: &str = "connector-google-account";

static GOOGLE_CONFIG: Mutex<Option<(String, String)>> = Mutex::new(None);

struct ActiveSignIn {
    code: Arc<DeviceCode>,
    cancel: CancellationToken,
    generation: u64,
}

struct RuntimeState {
    next_generation: u64,
    active: Option<ActiveSignIn>,
}

impl RuntimeState {
    fn new() -> Self {
        Self {
            next_generation: 0,
            active: None,
        }
    }
}

/// Owns Google sign-in state and the blocking runtime used by UniFFI calls.
#[derive(uniffi::Object)]
pub struct GoogleRuntime {
    vault: Arc<SecretVault>,
    client: Option<Arc<GoogleClient>>,
    state: Mutex<RuntimeState>,
    runtime: Option<tokio::runtime::Runtime>,
}

#[uniffi::export]
pub fn configure_google(client_id: String, client_secret: String) {
    *lock_config() = Some((client_id, client_secret));
}

#[uniffi::export]
#[expect(
    clippy::missing_errors_doc,
    reason = "UniFFI methods use the exported Google error enum"
)]
impl GoogleRuntime {
    #[uniffi::constructor]
    pub fn new(vault: Arc<SecretVault>, client_id: String, client_secret: String) -> Arc<Self> {
        let client = GoogleClient::new(client_id, client_secret)
            .ok()
            .map(Arc::new);
        Self::build(vault, client)
    }

    pub fn available(&self) -> bool {
        self.client.is_some()
    }

    pub fn status(&self) -> GoogleStatusView {
        let signed_in = self.vault.has(REFRESH_REFERENCE).unwrap_or(false);
        let account = signed_in
            .then(|| self.vault.reveal(ACCOUNT_REFERENCE).ok().flatten())
            .flatten();
        GoogleStatusView {
            available: self.available(),
            signed_in,
            account,
        }
    }

    pub fn start_sign_in(&self) -> Result<DeviceCodeView, GoogleRuntimeError> {
        let client = self.client()?;
        self.cancel_active();
        let runtime = self.runtime.as_ref().ok_or(GoogleRuntimeError::Other)?;
        let code = runtime
            .block_on(client.start_device_flow())
            .map_err(|error| map_google_error(&error))?;
        let view = DeviceCodeView {
            user_code: code.user_code.clone(),
            verification_url: code.verification_url.clone(),
            expires_in_seconds: code.expires_in,
        };
        let mut state = lock_state(&self.state);
        state.next_generation = state.next_generation.wrapping_add(1);
        let generation = state.next_generation;
        state.active = Some(ActiveSignIn {
            code: Arc::new(code),
            cancel: CancellationToken::new(),
            generation,
        });
        Ok(view)
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The poll result must clear only the matching active sign-in"
    )]
    pub fn complete_sign_in(&self) -> Result<GoogleAccountView, GoogleRuntimeError> {
        let client = self.client()?;
        let (code, cancel, generation) = self.active_sign_in()?;
        let runtime = self.runtime.as_ref().ok_or(GoogleRuntimeError::Other)?;
        let result = runtime.block_on(client.poll_device_flow(&code, &cancel));
        let sign_in = match result {
            Ok(sign_in) => sign_in,
            Err(error) => {
                let current = self.clear_active(generation);
                if !current {
                    return Err(GoogleRuntimeError::Cancelled);
                }
                return Err(map_google_error(&error));
            }
        };
        if !self.clear_active(generation) {
            return Err(GoogleRuntimeError::Cancelled);
        }
        self.save_sign_in(&sign_in)?;
        Ok(GoogleAccountView {
            account: sign_in.email,
        })
    }

    pub fn cancel_sign_in(&self) {
        if let Some(active) = lock_state(&self.state).active.as_ref() {
            active.cancel.cancel();
        }
    }

    pub fn disconnect(&self) -> bool {
        let token = match self.vault.reveal(REFRESH_REFERENCE) {
            Ok(Some(token)) => token,
            Ok(None) => return true,
            Err(_) => {
                self.delete_credentials();
                return false;
            }
        };
        let Some(client) = self.client.clone() else {
            self.delete_credentials();
            return false;
        };
        client.set_refresh_token(token);
        let Some(runtime) = self.runtime.as_ref() else {
            self.delete_credentials();
            return false;
        };
        let confirmed = runtime.block_on(client.revoke(&CancellationToken::new()));
        self.delete_credentials();
        confirmed
    }
}

impl GoogleRuntime {
    fn build(vault: Arc<SecretVault>, client: Option<Arc<GoogleClient>>) -> Arc<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .ok();
        Arc::new(Self {
            vault,
            client,
            state: Mutex::new(RuntimeState::new()),
            runtime,
        })
    }

    #[cfg(test)]
    pub(crate) fn with_client_for_test(
        vault: Arc<SecretVault>,
        client: Option<GoogleClient>,
    ) -> Arc<Self> {
        Self::build(vault, client.map(Arc::new))
    }

    fn client(&self) -> Result<Arc<GoogleClient>, GoogleRuntimeError> {
        self.client.clone().ok_or(GoogleRuntimeError::NotAvailable)
    }

    fn active_sign_in(
        &self,
    ) -> Result<(Arc<DeviceCode>, CancellationToken, u64), GoogleRuntimeError> {
        let state = lock_state(&self.state);
        let Some(active) = state.active.as_ref() else {
            return Err(GoogleRuntimeError::NotSignedIn);
        };
        Ok((
            Arc::clone(&active.code),
            active.cancel.clone(),
            active.generation,
        ))
    }

    fn cancel_active(&self) {
        if let Some(active) = lock_state(&self.state).active.as_ref() {
            active.cancel.cancel();
        }
    }

    fn clear_active(&self, generation: u64) -> bool {
        let mut state = lock_state(&self.state);
        if state
            .active
            .as_ref()
            .is_some_and(|active| active.generation == generation)
        {
            state.active = None;
            true
        } else {
            false
        }
    }

    fn save_sign_in(&self, sign_in: &SignIn) -> Result<(), GoogleRuntimeError> {
        self.vault
            .put(REFRESH_REFERENCE, sign_in.refresh_token())
            .map_err(|_| GoogleRuntimeError::Other)?;
        let account_result = match sign_in.email.as_deref() {
            Some(account) => self.vault.put(ACCOUNT_REFERENCE, account),
            None => self.vault.delete(ACCOUNT_REFERENCE),
        };
        if account_result.is_err() {
            drop(self.vault.delete(REFRESH_REFERENCE));
            return Err(GoogleRuntimeError::Other);
        }
        Ok(())
    }

    fn delete_credentials(&self) {
        drop(self.vault.delete(REFRESH_REFERENCE));
        drop(self.vault.delete(ACCOUNT_REFERENCE));
    }
}

fn map_google_error(error: &GoogleError) -> GoogleRuntimeError {
    match error {
        GoogleError::NotSignedIn | GoogleError::InvalidCredentials => {
            GoogleRuntimeError::NotSignedIn
        }
        GoogleError::SignInDenied => GoogleRuntimeError::SignInDenied,
        GoogleError::SignInExpired => GoogleRuntimeError::SignInExpired,
        GoogleError::Cancelled => GoogleRuntimeError::Cancelled,
        GoogleError::Offline => GoogleRuntimeError::NoNetwork,
        GoogleError::RateLimited { .. } => GoogleRuntimeError::RateLimited,
        GoogleError::NotAvailable
        | GoogleError::NotFound
        | GoogleError::TooLarge
        | GoogleError::BadId
        | GoogleError::BadRange
        | GoogleError::Protocol(_) => GoogleRuntimeError::Other,
    }
}

/// Builds the six Google tools for a session, or nothing when the build has no client pair or the
/// person has not signed in. A vault that cannot be read also gives nothing.
pub(crate) fn google_handler(vault: &SecretVault) -> Option<Arc<dyn tether_engine::ToolHandler>> {
    let (client_id, client_secret) = google_config()?;
    let refresh_token = vault.reveal(REFRESH_REFERENCE).ok().flatten()?;
    let client = tether_connectors::GoogleClient::new(client_id, client_secret).ok()?;
    client.set_refresh_token(refresh_token.clone());
    let mut redactor = vault_redactor(vault);
    redactor.register(&Secret::from_text(&refresh_token));
    let redactor: Arc<Redactor> = Arc::new(redactor);
    Some(Arc::new(tether_engine::GoogleTools::new(
        Arc::new(client),
        redactor,
    )))
}

pub(crate) fn google_config() -> Option<(String, String)> {
    lock_config()
        .as_ref()
        .filter(|(client_id, client_secret)| !client_id.is_empty() && !client_secret.is_empty())
        .cloned()
}

fn lock_config() -> MutexGuard<'static, Option<(String, String)>> {
    GOOGLE_CONFIG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn lock_state(state: &Mutex<RuntimeState>) -> MutexGuard<'_, RuntimeState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) fn google_config_test_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
