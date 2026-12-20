use std::sync::Arc;
use std::time::Duration;

use tether_engine::McpServerDefinition;
use tether_mcp::{
    BearerChallenge, Begin, McpError, McpServerConfig, McpSession, OAuthError, OAuthFlow,
    PastedClient, Secret, SignInRequest,
};
use tokio_util::sync::CancellationToken;

use super::oauth_registry::{OAuthRegistry, PendingOAuth, random_id};
use super::oauth_store::McpOAuthStore;
use super::{McpRuntime, map_store_error};
use crate::mcp_types::{McpRuntimeError, McpSignInStart};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

#[uniffi::export]
impl McpRuntime {
    /// Starts an OAuth sign-in for one HTTP MCP server.
    ///
    /// # Errors
    /// Returns a fixed error when the server or OAuth setup is invalid.
    pub fn begin_mcp_sign_in(
        &self,
        server_id: String,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<McpSignInStart, McpRuntimeError> {
        self.runtime
            .block_on(self.begin_sign_in_async(server_id, client_id, client_secret))
    }

    /// Waits for the browser redirect and completes one OAuth sign-in.
    ///
    /// # Errors
    /// Returns a fixed sign-in or storage error.
    pub fn wait_mcp_sign_in(&self, sign_in_id: String) -> Result<(), McpRuntimeError> {
        let (result, server_id) = self.runtime.block_on(self.wait_sign_in_async(sign_in_id));
        result?;
        self.apply_credential_change(&server_id)
    }

    /// Cancels a pending or waiting OAuth sign-in.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned strings across the boundary"
    )]
    pub fn cancel_mcp_sign_in(&self, sign_in_id: String) {
        self.oauth_registry.cancel(&sign_in_id);
    }

    /// Signs out one HTTP MCP server.
    ///
    /// # Errors
    /// Returns a fixed error when the server or credential store cannot be read or cleared.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI passes owned strings across the boundary"
    )]
    pub fn sign_out_mcp_server(&self, server_id: String) -> Result<(), McpRuntimeError> {
        self.runtime.block_on(self.sign_out_async(&server_id))?;
        self.apply_credential_change(&server_id)
    }
}

impl McpRuntime {
    /// Gives this runtime's own manager the new sign-in state, then the other open managers.
    /// The live sync skips the runtime that made the change, so it needs its own upsert.
    fn apply_credential_change(&self, server_id: &str) -> Result<(), McpRuntimeError> {
        let store = self.store()?;
        let server = store
            .load_mcp_server(server_id)
            .map_err(map_store_error)?
            .ok_or(McpRuntimeError::NotFound)?;
        let definition = super::definition_from_store(&store, &self.vault, &server)?;
        self.runtime
            .block_on(self.manager.upsert(definition))
            .map_err(|_| McpRuntimeError::Unavailable)?;
        self.sync_live(server_id);
        Ok(())
    }

    async fn begin_sign_in_async(
        &self,
        server_id: String,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<McpSignInStart, McpRuntimeError> {
        let store = self.store()?;
        let server = store
            .load_mcp_server(&server_id)
            .map_err(map_store_error)?
            .ok_or(McpRuntimeError::NotFound)?;
        if server.transport != "http" {
            return Err(McpRuntimeError::InvalidUrl);
        }
        if server.url.contains("${") {
            return Err(McpRuntimeError::SignInFailed);
        }
        let definition = super::definition_from_store(&store, &self.vault, &server)?;
        let challenge = probe_challenge(definition, &self.oauth_factory).await;
        self.begin_flow(server.id, server.url, challenge, client_id, client_secret)
            .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The OAuth flow needs the saved server and client inputs."
    )]
    async fn begin_flow(
        &self,
        server_id: String,
        server_url: String,
        challenge: Option<BearerChallenge>,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<McpSignInStart, McpRuntimeError> {
        let oauth_store = Arc::new(
            McpOAuthStore::new(&self.vault, &server_id)
                .map_err(|_| McpRuntimeError::Unavailable)?,
        );
        let client = client_id.map(|client_id| PastedClient {
            client_id,
            client_secret: client_secret.map(|secret| Secret::from_text(&secret)),
        });
        let url_http = Arc::clone(&self.oauth_http);
        let begin = OAuthFlow::new(url_http, oauth_store, Arc::new(super::now_ms))
            .begin(SignInRequest {
                server_url,
                challenge,
                client,
                extra_scope: None,
            })
            .await
            .map_err(map_oauth)?;
        match begin {
            Begin::NeedsClientId { host } => Ok(McpSignInStart::NeedsClientId { host }),
            Begin::Ready(pending) => {
                let authorize_url = pending.authorize_url().to_owned();
                let sign_in_id = unique_sign_in_id(&self.oauth_registry)?;
                drop(
                    self.oauth_registry
                        .insert(sign_in_id.clone(), server_id, pending),
                );
                Ok(McpSignInStart::Ready {
                    sign_in_id,
                    authorize_url,
                })
            }
        }
    }

    async fn wait_sign_in_async(
        &self,
        sign_in_id: String,
    ) -> (Result<(), McpRuntimeError>, String) {
        let Some((entry, cancel)) = self.oauth_registry.start_wait(&sign_in_id) else {
            return (Err(McpRuntimeError::NotFound), String::new());
        };
        let server_id = entry.server_id.clone();
        let result = self.complete_pending(entry, &cancel).await;
        self.oauth_registry.finish_active(&sign_in_id);
        (result, server_id)
    }

    async fn complete_pending(
        &self,
        entry: PendingOAuth,
        cancel: &CancellationToken,
    ) -> Result<(), McpRuntimeError> {
        let oauth_store = Arc::new(
            McpOAuthStore::new(&self.vault, &entry.server_id)
                .map_err(|_| McpRuntimeError::Unavailable)?,
        );
        let flow = OAuthFlow::new(
            Arc::clone(&self.oauth_http),
            oauth_store,
            Arc::new(super::now_ms),
        );
        flow.complete(entry.pending, SIGN_IN_TIMEOUT, cancel)
            .await
            .map_err(map_oauth)
    }

    async fn sign_out_async(&self, server_id: &str) -> Result<(), McpRuntimeError> {
        let store = self.store()?;
        let server = store
            .load_mcp_server(server_id)
            .map_err(map_store_error)?
            .ok_or(McpRuntimeError::NotFound)?;
        if server.transport != "http" {
            return Err(McpRuntimeError::InvalidUrl);
        }
        let oauth_store = Arc::new(
            McpOAuthStore::new(&self.vault, server_id).map_err(|_| McpRuntimeError::Unavailable)?,
        );
        OAuthFlow::new(
            Arc::clone(&self.oauth_http),
            oauth_store,
            Arc::new(super::now_ms),
        )
        .sign_out()
        .await
        .map_err(map_oauth)
    }
}

fn unique_sign_in_id(registry: &OAuthRegistry) -> Result<String, McpRuntimeError> {
    for _ in 0..4 {
        let id = random_id().ok_or(McpRuntimeError::SignInFailed)?;
        let free = !registry.contains(&id);
        if free {
            return Ok(id);
        }
    }
    Err(McpRuntimeError::SignInFailed)
}

async fn probe_challenge(
    definition: McpServerDefinition,
    factory: &tether_engine::McpTransportFactory,
) -> Option<BearerChallenge> {
    let config = config_from_definition(&definition);
    let transport = factory(&config).ok()?;
    let cancel = CancellationToken::new();
    let result = tokio::time::timeout(
        PROBE_TIMEOUT,
        McpSession::connect(config, transport, cancel),
    )
    .await
    .ok()?;
    match result {
        Err(McpError::AuthRequired { challenge, .. }) => Some(challenge),
        Ok(mut session) => {
            drop(session.close().await);
            None
        }
        Err(_) => None,
    }
}

fn config_from_definition(definition: &McpServerDefinition) -> McpServerConfig {
    McpServerConfig {
        name: definition.name.clone(),
        url: definition.url.clone(),
        headers: definition
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), Secret::new(value.expose().to_vec())))
            .collect(),
        url_secrets: definition
            .url_secrets
            .iter()
            .map(|(name, value)| (name.clone(), Secret::new(value.expose().to_vec())))
            .collect(),
    }
}

pub(crate) fn map_oauth(error: OAuthError) -> McpRuntimeError {
    match error {
        OAuthError::Timeout => McpRuntimeError::SignInTimedOut,
        OAuthError::Cancelled => McpRuntimeError::SignInCancelled,
        OAuthError::Denied => McpRuntimeError::SignInDenied,
        OAuthError::Discovery
        | OAuthError::Registration
        | OAuthError::NeedsClientId
        | OAuthError::Exchange
        | OAuthError::Storage
        | OAuthError::Invalid => McpRuntimeError::SignInFailed,
    }
}
