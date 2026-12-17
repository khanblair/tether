use std::path::PathBuf;
use std::sync::Arc;

use tether_store::Store;
use tether_vcs::{CloneError, GithubError};

use super::super::{GitRuntime, GitRuntimeError, ShallowChoiceView};
use super::{map_clone_error, map_github_error};
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct NoProgress;

impl crate::CloneProgressView for NoProgress {
    fn on_progress(&self, _phase: String, _received: u64, _total: Option<u64>) {}
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "the assertions cover every CloneError mapping"
)]
fn clone_errors_map_to_runtime_errors() {
    assert!(matches!(
        map_clone_error(CloneError::Unauthorized),
        GitRuntimeError::GithubCredentials
    ));
    assert!(matches!(
        map_clone_error(CloneError::NotFound),
        GitRuntimeError::NotFound
    ));
    assert!(matches!(
        map_clone_error(CloneError::Network),
        GitRuntimeError::GithubNetwork
    ));
    assert!(matches!(
        map_clone_error(CloneError::Cancelled),
        GitRuntimeError::Repository { detail } if detail == "clone cancelled"
    ));
    assert!(matches!(
        map_clone_error(CloneError::InvalidUrl),
        GitRuntimeError::Repository { detail } if detail == "clone URL is invalid"
    ));
    assert!(matches!(
        map_clone_error(CloneError::DestinationNotEmpty),
        GitRuntimeError::Repository { detail } if detail == "clone destination is not empty"
    ));
    assert!(matches!(
        map_clone_error(CloneError::Failed),
        GitRuntimeError::Repository { detail } if detail == "clone failed"
    ));
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "the assertions cover every GithubError mapping"
)]
fn github_errors_map_to_runtime_errors() {
    assert!(matches!(
        map_github_error(&GithubError::BadCredentials),
        GitRuntimeError::GithubCredentials
    ));
    assert!(matches!(
        map_github_error(&GithubError::Forbidden {
            message: "forbidden".into()
        }),
        GitRuntimeError::GithubCredentials
    ));
    assert!(matches!(
        map_github_error(&GithubError::NotFoundOrNoAccess),
        GitRuntimeError::NotFound
    ));
    assert!(matches!(
        map_github_error(&GithubError::Retryable),
        GitRuntimeError::GithubNetwork
    ));
    assert!(matches!(
        map_github_error(&GithubError::RateLimited { reset_at: 1 }),
        GitRuntimeError::GithubResponse
    ));
    assert!(matches!(
        map_github_error(&GithubError::Validation {
            messages: Vec::new()
        }),
        GitRuntimeError::GithubResponse
    ));
    assert!(matches!(
        map_github_error(&GithubError::InvalidResponse),
        GitRuntimeError::GithubResponse
    ));
    assert!(matches!(
        map_github_error(&GithubError::InvalidRequest),
        GitRuntimeError::GithubResponse
    ));
}

#[test]
fn failed_clone_returns_the_clone_error_after_project_cleanup() {
    let (directory, runtime, database, workspaces) = runtime();
    let error = runtime
        .clone_repository(
            "file:///missing-tether-fixture",
            Some("missing".into()),
            ShallowChoiceView::Full,
            Arc::new(NoProgress),
        )
        .expect_err("missing clone");

    assert!(matches!(error, GitRuntimeError::NotFound));
    assert_eq!(
        Store::open(&database)
            .expect("store")
            .list_projects()
            .expect("projects")
            .len(),
        0
    );
    assert!(
        workspaces
            .read_dir()
            .map_or(true, |entries| entries.count() == 0)
    );
    assert!(!error.to_string().contains("clone failed"));
    drop(directory);
}

fn runtime() -> (tempfile::TempDir, Arc<GitRuntime>, PathBuf, PathBuf) {
    let directory = tempfile::tempdir().expect("fixture directory");
    let database = directory.path().join("tether.db");
    let workspaces = directory.path().join("workspaces");
    let vault = SecretVault::new(
        directory
            .path()
            .join("secrets")
            .to_string_lossy()
            .into_owned(),
        Arc::new(PlainPlatform),
    );
    let runtime = GitRuntime::new(
        database.to_str().expect("database path"),
        workspaces.to_str().expect("workspace path"),
        vault,
    )
    .expect("runtime");
    (directory, runtime, database, workspaces)
}
