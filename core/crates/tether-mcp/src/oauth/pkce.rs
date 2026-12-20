use std::fmt;

use sha2::{Digest, Sha256};
use thiserror::Error;

/// PKCE values and the state used by an authorization request.
pub(crate) struct Pkce {
    verifier: String,
    challenge: String,
    state: String,
}

impl fmt::Debug for Pkce {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pkce")
            .field("verifier", &"<redacted>")
            .field("challenge", &"<redacted>")
            .field("state", &"<redacted>")
            .finish()
    }
}

/// Errors while generating PKCE values.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PkceError {
    /// The operating system did not provide random bytes.
    #[error("randomness is unavailable")]
    Randomness,
}

impl Pkce {
    /// Generates a verifier, S256 challenge, and random state.
    pub(crate) fn generate() -> Result<Self, PkceError> {
        let mut verifier_bytes = [0_u8; 32];
        let mut state_bytes = [0_u8; 32];
        getrandom::fill(&mut verifier_bytes).map_err(|_| PkceError::Randomness)?;
        getrandom::fill(&mut state_bytes).map_err(|_| PkceError::Randomness)?;
        let verifier = base64url(&verifier_bytes);
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        Ok(Self {
            verifier,
            challenge,
            state: base64url(&state_bytes),
        })
    }

    /// Returns the code verifier for the token request.
    #[must_use]
    pub(crate) fn verifier(&self) -> &str {
        &self.verifier
    }

    /// Returns the S256 code challenge.
    #[must_use]
    pub(crate) fn challenge(&self) -> &str {
        &self.challenge
    }

    /// Returns the authorization state.
    #[must_use]
    pub(crate) fn state(&self) -> &str {
        &self.state
    }
}

pub(crate) fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = usize::from(chunk[0]);
        let second = chunk.get(1).copied().map_or(0, usize::from);
        let third = chunk.get(2).copied().map_or(0, usize::from);
        output.push(ALPHABET[first >> 2] as char);
        output.push(ALPHABET[((first & 3) << 4) | (second >> 4)] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[((second & 15) << 2) | (third >> 6)] as char);
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[third & 63] as char);
        }
    }
    output
}
