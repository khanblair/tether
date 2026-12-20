use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::{SecretsPlatform, SecretsPlatformFailure};

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(&self, wrapped: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct FailingPlatform {
    calls: AtomicUsize,
}

impl SecretsPlatform for FailingPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 1 {
            Err(SecretsPlatformFailure::Failed {
                detail: "write failed".into(),
            })
        } else {
            Ok(plaintext)
        }
    }

    fn unwrap(&self, wrapped: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

fn runtime(dir: &std::path::Path, platform: Arc<dyn SecretsPlatform>) -> Arc<McpRuntime> {
    let database = dir.join("tether.db");
    let vault = SecretVault::new(dir.join("secrets").display().to_string(), platform);
    let store = Store::open(&database).unwrap();
    let manager = manager_from_store(&store, &vault).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    Arc::new(McpRuntime {
        database_path: database.display().to_string(),
        vault,
        manager,
        runtime,
        oauth_registry: Arc::new(crate::mcp::oauth_registry::OAuthRegistry::new()),
        oauth_http: Arc::new(tether_mcp::ReqwestOAuthHttp::new().unwrap()),
        oauth_factory: default_http_factory(),
    })
}

#[test]
fn settings_http_add_saves_header_under_a_valid_reference() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp",
            vec![McpHeaderInput {
                name: "Authorization".into(),
                value: "Bearer value".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let store = Store::open(Path::new(&runtime.database_path)).unwrap();
    let row = store.mcp_server_headers(&id).unwrap().remove(0);
    assert!(
        row.secret_ref
            .starts_with(&format!("mcp-{}-h-", id.to_ascii_lowercase()))
    );
    assert_eq!(
        runtime.vault.reveal(&row.secret_ref).unwrap(),
        Some("Bearer value".into())
    );
    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.header_names, vec!["Authorization"]);
    assert!(format!("{view:?}").contains("Authorization"));
    assert!(!format!("{view:?}").contains("Bearer value"));
}

#[test]
fn settings_stdio_add_saves_environment_value() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform));
    let id = runtime
        .add_stdio_mcp_server(
            "local",
            "server",
            Vec::new(),
            vec![McpEnvEntryInput {
                name: "TOKEN".into(),
                value: "value".into(),
            }],
        )
        .unwrap();
    let store = Store::open(Path::new(&runtime.database_path)).unwrap();
    let row = store.mcp_server_env(&id).unwrap().remove(0);
    assert!(
        row.secret_ref
            .starts_with(&format!("mcp-{}-e-", id.to_ascii_lowercase()))
    );
    assert_eq!(
        runtime.vault.reveal(&row.secret_ref).unwrap(),
        Some("value".into())
    );
}

#[test]
fn settings_stdio_view_keeps_quoted_and_spaced_args() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform));
    runtime
        .add_stdio_mcp_server(
            "local",
            "node",
            vec!["server.js".into(), "two words".into(), "'quoted'".into()],
            Vec::new(),
        )
        .unwrap();

    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.command, Some("node".into()));
    assert_eq!(view.args, vec!["server.js", "two words", "'quoted'"]);
}

#[test]
fn settings_secret_write_failure_removes_every_written_reference() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(
        dir.path(),
        Arc::new(FailingPlatform {
            calls: AtomicUsize::new(0),
        }),
    );
    assert!(
        runtime
            .add_stdio_mcp_server(
                "local",
                "server",
                Vec::new(),
                vec![
                    McpEnvEntryInput {
                        name: "ONE".into(),
                        value: "one".into()
                    },
                    McpEnvEntryInput {
                        name: "TWO".into(),
                        value: "two".into()
                    },
                ],
            )
            .is_err()
    );
    assert_eq!(
        Store::open(Path::new(&runtime.database_path))
            .unwrap()
            .list_mcp_servers()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(runtime.vault.store.references().unwrap().len(), 0);
}
