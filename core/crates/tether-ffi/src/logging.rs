//! Redacted, size-rotated logs that can safely be shared with support.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tether_secrets::{RedactingWriter, Redactor, Secret, SecretRef, redact_text_for_export};

use crate::SecretVault;

const MAX_LOG_BYTES: u64 = 1024 * 1024;
const ROTATIONS: u8 = 3;
const KNOWN_REFERENCES: &[&str] = &[
    "provider-anthropic",
    "provider-openai",
    "provider-gemini",
    "provider-deepseek",
    "provider-openrouter",
    "github-oauth",
];

/// A logging operation failed without exposing paths or secret values.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum LoggingError {
    /// The log directory or destination could not be accessed.
    #[error("logging is unavailable")]
    Unavailable,
}

/// Owns the process log location and its current secret source.
#[derive(uniffi::Object)]
pub struct LogGuard {
    dir: PathBuf,
    vault: Arc<SecretVault>,
}

/// Registers one secret, using the GitHub token rules when `github` is set.
fn register_secret(redactor: &mut Redactor, github: bool, secret: &Secret) {
    if github {
        redactor.register_github_token(secret);
    } else {
        redactor.register(secret);
    }
}

/// Builds a redactor from the secrets currently present in the vault.
pub(crate) fn vault_redactor(vault: &SecretVault) -> Redactor {
    let mut redactor = Redactor::default();
    if let Ok(secrets) = vault.store.all() {
        for (reference, secret) in secrets {
            register_secret(
                &mut redactor,
                reference.as_str().contains("github"),
                &secret,
            );
        }
        return redactor;
    }
    for reference in KNOWN_REFERENCES {
        let Ok(reference) = SecretRef::new(reference) else {
            continue;
        };
        let Ok(Some(secret)) = vault.store.get(&reference) else {
            continue;
        };
        register_secret(&mut redactor, reference.as_str() == "github-oauth", &secret);
    }
    redactor
}

/// Starts redacted logging in `log_dir`.
///
/// # Errors
/// Returns `Unavailable` when the log directory cannot be created.
#[uniffi::export]
pub fn init_logging(
    log_dir: String,
    vault: Arc<SecretVault>,
) -> Result<Arc<LogGuard>, LoggingError> {
    let dir = PathBuf::from(log_dir);
    fs::create_dir_all(&dir).map_err(|_| LoggingError::Unavailable)?;
    Ok(Arc::new(LogGuard { dir, vault }))
}

#[uniffi::export]
impl LogGuard {
    /// Appends one line after redacting secret values and key-shaped tokens.
    ///
    /// # Errors
    /// Returns `Unavailable` when the log cannot be opened or written.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "The FFI method takes an owned String from Kotlin"
    )]
    pub fn write_line(&self, line: String) -> Result<(), LoggingError> {
        let path = self.dir.join("tether.log");
        rotate_if_needed(&path)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|_| LoggingError::Unavailable)?;
        let mut writer = RedactingWriter::new(file, Arc::new(vault_redactor(&self.vault)));
        writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush())
            .map_err(|_| LoggingError::Unavailable)
    }

    /// Writes a redacted copy of all current and rotated logs.
    ///
    /// # Errors
    /// Returns `Unavailable` when the destination cannot be written.
    pub fn export_logs(&self, destination: String) -> Result<(), LoggingError> {
        let redactor = vault_redactor(&self.vault);
        let mut output = String::new();
        let texts = log_paths(&self.dir)
            .into_iter()
            .filter_map(|path| fs::read_to_string(path).ok());
        for text in texts {
            output.push_str(&redact_text_for_export(&text, &redactor));
        }
        fs::write(destination, output).map_err(|_| LoggingError::Unavailable)
    }

    /// Refreshes the vault-backed redactor on the next write or export.
    pub fn refresh(&self) {}
}

fn rotate_if_needed(path: &Path) -> Result<(), LoggingError> {
    let too_large = fs::metadata(path).is_ok_and(|metadata| metadata.len() >= MAX_LOG_BYTES);
    if !too_large {
        return Ok(());
    }
    let oldest = path.with_extension("log.2");
    drop(fs::remove_file(&oldest));
    for index in (1..ROTATIONS).rev() {
        let from = path.with_extension(format!("log.{index}"));
        let to = path.with_extension(format!("log.{}", index + 1));
        if from.exists() {
            fs::rename(from, to).map_err(|_| LoggingError::Unavailable)?;
        }
    }
    fs::rename(path, path.with_extension("log.1")).map_err(|_| LoggingError::Unavailable)
}

fn log_paths(dir: &Path) -> [PathBuf; 3] {
    [
        dir.join("tether.log"),
        dir.join("tether.log.1"),
        dir.join("tether.log.2"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scramble;

    impl crate::SecretsPlatform for Scramble {
        fn wrap(
            &self,
            plaintext: Vec<u8>,
            _context: Vec<u8>,
        ) -> Result<Vec<u8>, crate::SecretsPlatformFailure> {
            Ok(plaintext.into_iter().map(|byte| byte ^ 0x55).collect())
        }

        fn unwrap(
            &self,
            wrapped: Vec<u8>,
            _context: Vec<u8>,
        ) -> Result<Vec<u8>, crate::SecretsPlatformFailure> {
            Ok(wrapped.into_iter().map(|byte| byte ^ 0x55).collect())
        }
    }

    #[test]
    fn paths_are_newest_first() {
        let paths = log_paths(Path::new("logs"));
        assert_eq!(paths[0], PathBuf::from("logs/tether.log"));
        assert_eq!(paths[2], PathBuf::from("logs/tether.log.2"));
    }

    #[test]
    fn ffi_log_and_export_never_contain_a_vault_value() {
        let root = tempfile::tempdir().unwrap();
        let vault = SecretVault::new(
            root.path().join("secrets").to_string_lossy().into_owned(),
            Arc::new(Scramble),
        );
        let secret = "vault-private-value-12345";
        vault.put("provider-openai", secret).unwrap();
        let guard = init_logging(
            root.path().join("logs").to_string_lossy().into_owned(),
            vault,
        )
        .unwrap();
        guard
            .write_line(format!(
                "request value: {secret}\nAuthorization: Bearer {secret}"
            ))
            .unwrap();
        let destination = root.path().join("export.log");
        guard
            .export_logs(destination.to_string_lossy().into_owned())
            .unwrap();
        let log = std::fs::read_to_string(root.path().join("logs/tether.log")).unwrap();
        let export = std::fs::read_to_string(destination).unwrap();
        assert!(!log.contains(secret));
        assert!(!export.contains(secret));
    }
}
