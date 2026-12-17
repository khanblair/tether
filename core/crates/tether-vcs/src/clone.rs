//! Repository cloning through gitoxide.

use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::{error::Error as StdError, io::ErrorKind};

use tether_secrets::Secret;
use thiserror::Error;

use crate::{CancellationToken, Repo};

/// A clone progress phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClonePhase {
    /// Resolving the remote.
    Resolving,
    /// Receiving pack data.
    Receiving,
    /// Checking out files.
    CheckingOut,
}

/// Receives throttled clone progress updates.
pub trait CloneProgress: Send + Sync {
    /// Reports a phase and optional byte counts.
    fn update(&self, phase: ClonePhase, received: u64, total: Option<u64>);
}

/// A clone request.
#[derive(Debug)]
pub struct CloneRequest {
    /// Remote URL.
    pub url: String,
    /// Destination folder.
    pub dest: PathBuf,
    /// Optional shallow depth.
    pub depth: Option<u32>,
    /// Optional remote branch to check out.
    pub branch: Option<String>,
    /// Optional GitHub token.
    pub credentials: Option<Secret>,
}

#[derive(Clone, Copy)]
pub(crate) struct CloneInnerOptions<'a> {
    pub(crate) progress: &'a dyn CloneProgress,
    pub(crate) cancel: &'a std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) credential_host: &'a str,
}

/// Clone failures. Credentials are never stored in this error.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CloneError {
    /// The URL scheme or URL authority is not permitted.
    #[error("clone URL is invalid")]
    InvalidUrl,
    /// The destination is not empty.
    #[error("clone destination is not empty")]
    DestinationNotEmpty,
    /// The transfer was cancelled.
    #[error("clone cancelled")]
    Cancelled,
    /// The remote rejected or did not receive credentials.
    #[error("clone credentials were rejected")]
    Unauthorized,
    /// The remote repository was not found.
    #[error("repository was not found")]
    NotFound,
    /// The remote could not be reached.
    #[error("clone network request failed")]
    Network,
    /// The clone failed.
    #[error("clone failed")]
    Failed,
}

/// Clones a repository into an atomic temporary sibling and returns the opened result.
///
/// # Errors
/// Returns an error for unsupported URLs, non-empty destinations, cancellation, or transfer failures.
pub fn clone(
    request: CloneRequest,
    progress: &dyn CloneProgress,
    cancel: &CancellationToken,
) -> Result<Repo, CloneError> {
    let url = validate_url(&request.url)?;
    validate_destination(&request.dest)?;
    if cancel.is_cancelled() {
        return Err(CloneError::Cancelled);
    }
    progress.update(ClonePhase::Resolving, 0, None);
    let temp = temporary_destination(&request.dest);
    let atomic = cancel.atomic();
    let result = clone_inner(
        &url,
        &request,
        &temp,
        CloneInnerOptions {
            progress,
            cancel: &atomic,
            credential_host: "github.com",
        },
    );
    match result {
        Ok(()) if !cancel.is_cancelled() => {
            fs::rename(&temp, &request.dest).map_err(|_| CloneError::Failed)?;
            progress.update(ClonePhase::CheckingOut, 1, Some(1));
            Repo::open(request.dest).map_err(|_| CloneError::Failed)
        }
        Ok(()) | Err(CloneError::Cancelled) => {
            remove_temp(&temp);
            Err(CloneError::Cancelled)
        }
        Err(error) => {
            remove_temp(&temp);
            Err(error)
        }
    }
}

pub(crate) fn clone_inner(
    url: &str,
    request: &CloneRequest,
    temp: &Path,
    options: CloneInnerOptions<'_>,
) -> Result<(), CloneError> {
    let mut prep = gix::clone::PrepareFetch::new(
        url,
        temp,
        gix::create::Kind::WithWorktree,
        gix::create::Options {
            destination_must_be_empty: Some(true),
            ..Default::default()
        },
        gix::open::Options::default(),
    )
    .map_err(|_| CloneError::Failed)?;
    if let Some(depth) = request.depth {
        let depth = NonZeroU32::new(depth).ok_or(CloneError::InvalidUrl)?;
        prep = prep.with_shallow(gix::remote::fetch::Shallow::DepthAtRemote(depth));
    }
    if let Some(branch) = &request.branch {
        prep = prep
            .with_ref_name(Some(branch.as_str()))
            .map_err(|_| CloneError::Failed)?;
    }
    if let Some(secret) = &request.credentials {
        let text = secret
            .expose_text()
            .map_err(|_| CloneError::Failed)?
            .to_owned();
        let credential_host = options.credential_host.to_owned();
        prep = prep.configure_connection(move |connection| {
            let text = text.clone();
            let credential_host = credential_host.clone();
            connection
                .set_credentials(move |action| credential_action(&action, &text, &credential_host));
            Ok(())
        });
    }
    options.progress.update(ClonePhase::Receiving, 0, None);
    let mut checkout = prep
        .fetch_then_checkout(gix::progress::Discard, options.cancel)
        .map_err(|error| clone_error(&error, options.cancel))?
        .0;
    if options.cancel.load(Ordering::Acquire) {
        return Err(CloneError::Cancelled);
    }
    options.progress.update(ClonePhase::CheckingOut, 1, Some(1));
    let _ = checkout
        .main_worktree(gix::progress::Discard, options.cancel)
        .map_err(|_| checkout_error(options.cancel))?;
    Ok(())
}

/// A checkout failure is a local disk problem, so it is never reported as a network or access
/// failure. Only a cancel changes it.
fn checkout_error(cancel: &std::sync::Arc<std::sync::atomic::AtomicBool>) -> CloneError {
    if cancel.load(Ordering::Acquire) {
        CloneError::Cancelled
    } else {
        CloneError::Failed
    }
}

fn clone_error(
    error: &gix::Error,
    cancel: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> CloneError {
    if cancel.load(Ordering::Acquire) {
        CloneError::Cancelled
    } else {
        classify_gix_error(error)
    }
}

/// Sorts a failed fetch into what the person can act on: access refused, repository missing, or
/// no connection. `gix` 0.90 does not expose these as stable public error types, so this walks
/// the `source()` chain and matches the messages and `io::Error` kinds that `gix` and its HTTP
/// client produce. The strings come from real runs against GitHub and are pinned in
/// `clone_tests.rs`; check them again when `gix` is upgraded. Access refused wins over the rest,
/// and a missing repository wins over a generic transport failure, because `gix` wraps an HTTP
/// 404 in the same `io::Error` kind as a dropped connection.
pub(crate) fn classify_gix_error(error: &(dyn StdError + 'static)) -> CloneError {
    let mut current = Some(error);
    let mut not_found = false;
    let mut network = false;

    while let Some(error) = current {
        match classify_error_entry(error) {
            Some(CloneError::Unauthorized) => return CloneError::Unauthorized,
            Some(CloneError::NotFound) => not_found = true,
            Some(CloneError::Network) => network = true,
            _ => {}
        }
        current = error.source();
    }

    if not_found {
        CloneError::NotFound
    } else if network {
        CloneError::Network
    } else {
        CloneError::Failed
    }
}

fn classify_error_entry(error: &(dyn StdError + 'static)) -> Option<CloneError> {
    let message = error.to_string();
    if is_unauthorized_message(&message) {
        return Some(CloneError::Unauthorized);
    }
    if is_not_found_message(&message) {
        return Some(CloneError::NotFound);
    }
    if error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == ErrorKind::NotFound)
    {
        return Some(CloneError::NotFound);
    }
    if is_network_message(&message) || is_network_io(error) {
        return Some(CloneError::Network);
    }
    None
}

fn is_unauthorized_message(message: &str) -> bool {
    message == "Unauthenticated"
        || message.starts_with("No credentials were returned at all")
        || message.starts_with("Credentials provided for ")
        || message == "Received HTTP status 401"
        || message == "Received HTTP status 403"
        || message.starts_with("HTTP status client error (401 ")
        || message.starts_with("HTTP status client error (403 ")
}

fn is_not_found_message(message: &str) -> bool {
    message == "Received HTTP status 404" || message.starts_with("HTTP status client error (404 ")
}

fn is_network_io(error: &(dyn StdError + 'static)) -> bool {
    error.downcast_ref::<std::io::Error>().is_some_and(|error| {
        matches!(
            error.kind(),
            ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::NotConnected
                | ErrorKind::AddrInUse
                | ErrorKind::AddrNotAvailable
                | ErrorKind::TimedOut
                | ErrorKind::UnexpectedEof
                | ErrorKind::BrokenPipe
                | ErrorKind::Other
        )
    })
}

fn is_network_message(message: &str) -> bool {
    let lowercase = message.to_ascii_lowercase();
    message.starts_with("error sending request for url ")
        || message.starts_with("client error (Connect)")
        || message == "tcp connect error"
        || message.starts_with("Connection refused")
        || lowercase.contains("dns")
        || lowercase.contains("tls")
        || lowercase.contains("timed out")
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "gix credentials requires a fallible callback"
)]
pub(crate) fn credential_action(
    action: &gix::credentials::helper::Action,
    token: &str,
    allowed_host: &str,
) -> gix::Result<Option<gix::credentials::protocol::Outcome>> {
    let gix::credentials::helper::Action::Get(context) = action else {
        return Ok(None);
    };
    let mut context = context.clone();
    if context.destructure_url_in_place(false).is_err()
        || context.host.as_deref() != Some(allowed_host)
    {
        return Ok(None);
    }
    Ok(Some(gix::credentials::protocol::Outcome {
        identity: gix::sec::identity::Account {
            username: "x-access-token".to_owned(),
            password: token.to_owned(),
            oauth_refresh_token: None,
        },
        next: context.into(),
    }))
}

fn validate_url(url: &str) -> Result<String, CloneError> {
    let parsed = reqwest::Url::parse(url).map_err(|_| CloneError::InvalidUrl)?;
    if parsed.username() != "" || parsed.password().is_some() {
        return Err(CloneError::InvalidUrl);
    }
    match parsed.scheme() {
        "https" | "file" => Ok(parsed.to_string()),
        _ => Err(CloneError::InvalidUrl),
    }
}
fn validate_destination(dest: &Path) -> Result<(), CloneError> {
    if dest.exists()
        && fs::read_dir(dest)
            .map_err(|_| CloneError::DestinationNotEmpty)?
            .next()
            .is_some()
    {
        return Err(CloneError::DestinationNotEmpty);
    }
    Ok(())
}
fn temporary_destination(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|v| v.to_string_lossy())
        .unwrap_or_default();
    dest.with_file_name(format!(".{name}.tether-clone-{}", std::process::id()))
}
fn remove_temp(path: &Path) {
    if fs::remove_dir_all(path).is_err() {}
}
