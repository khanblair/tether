//! Secret references wrapped by the platform keystore.
//!
//! The core never holds an encryption key. [`SecretStore`] asks the platform (Android
//! Keystore today) to wrap each secret, and keeps only the wrapped bytes in
//! `secrets/<reference>.bin`.

mod credential_prefixes;
mod error;
mod platform;
mod redaction;
mod reference;
mod secret;
mod store;

pub use credential_prefixes::starts_with_credential_prefix;
pub use error::SecretsError;
pub use platform::{PlatformError, SecretsPlatform};
pub use redaction::{RedactingWriter, Redactor, StreamingRedactor, redact_text_for_export};
pub use reference::SecretRef;
pub use secret::Secret;
pub use store::SecretStore;

#[cfg(test)]
mod redaction_tests;
#[cfg(test)]
mod s7_tests;
#[cfg(test)]
mod store_tests;
