use std::sync::Arc;

use tether_mcp::{CredentialError, CredentialStore, OAuthCredential, Secret};
use tether_secrets::SecretRef;

use crate::SecretVault;

pub(crate) struct McpOAuthStore {
    store: Arc<tether_secrets::SecretStore>,
    reference: SecretRef,
}

impl McpOAuthStore {
    pub(crate) fn new(vault: &SecretVault, server_id: &str) -> Result<Self, CredentialError> {
        let reference = SecretRef::new(&format!("mcp-oauth-{}", server_id.to_ascii_lowercase()))
            .map_err(|_| CredentialError::Store)?;
        Ok(Self {
            store: Arc::clone(&vault.store),
            reference,
        })
    }

    pub(crate) fn exists(&self) -> Result<bool, CredentialError> {
        self.store
            .exists(&self.reference)
            .map_err(|_| CredentialError::Store)
    }
}

impl CredentialStore for McpOAuthStore {
    fn load(&self) -> Result<Option<OAuthCredential>, CredentialError> {
        let Some(secret) = self
            .store
            .get(&self.reference)
            .map_err(|_| CredentialError::Store)?
        else {
            return Ok(None);
        };
        OAuthCredential::from_bytes(secret.expose())
            .map(Some)
            .map_err(|_| CredentialError::Invalid)
    }

    fn save(&self, credential: &OAuthCredential) -> Result<(), CredentialError> {
        let bytes = credential.to_bytes()?;
        self.store
            .put(&self.reference, &Secret::new(bytes))
            .map_err(|_| CredentialError::Store)
    }

    fn clear(&self) -> Result<(), CredentialError> {
        self.store
            .delete(&self.reference)
            .map_err(|_| CredentialError::Store)
    }
}
