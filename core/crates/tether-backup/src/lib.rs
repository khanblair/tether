//! In-app backup files: the manifest, authenticated encryption with a passphrase, and the zip
//! container. The platform layer decides where a backup is saved; this crate only reads and writes
//! local files.

use thiserror::Error;

pub mod create;
pub mod crypt;
pub mod manifest;
pub mod read;
mod read_copy;

mod create_support;

pub use crypt::{KdfParams, decrypt, encrypt, encrypt_with, is_encrypted};
pub use manifest::{
    BackupFile, BackupManifest, BackupProject, FORMAT, MANIFEST_PATH, is_safe_relative_path,
};

#[cfg(test)]
mod crypt_tests;

#[cfg(test)]
mod manifest_tests;

#[cfg(test)]
mod backup_tests;

/// Errors returned while reading, writing, or validating a backup.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum BackupError {
    /// The input does not start with the Tether backup magic.
    #[error("the input is not a Tether backup")]
    NotABackup,
    /// The backup header uses unsupported or unsafe parameters.
    #[error("the backup format is not supported")]
    UnsupportedFormat,
    /// The first encrypted chunk could not be authenticated.
    #[error("the passphrase is wrong")]
    WrongPassphrase,
    /// An encrypted chunk after the first could not be authenticated.
    #[error("the backup is corrupt")]
    Corrupt,
    /// The encrypted stream ends before its authenticated last chunk.
    #[error("the backup is truncated")]
    Truncated,
    /// The passphrase is empty.
    #[error("the passphrase must not be empty")]
    EmptyPassphrase,
    /// The operation was cancelled by its progress callback.
    #[error("backup operation cancelled")]
    Cancelled,
    /// An encrypted backup needs a passphrase.
    #[error("a passphrase is required for this backup")]
    PassphraseRequired,
    /// An input or output operation failed.
    #[error("backup I/O failed: {detail}")]
    Io {
        /// The underlying I/O error text.
        detail: String,
    },
    /// The manifest is invalid.
    #[error("invalid backup manifest: {detail}")]
    InvalidManifest {
        /// The validation or parsing detail.
        detail: String,
    },
}
