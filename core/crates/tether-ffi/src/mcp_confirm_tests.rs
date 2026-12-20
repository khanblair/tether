//! Tests that a stdio MCP server runs only after the user confirms its command.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tether_engine::{McpManager, McpServerDefinition};
use tether_mcp::{
    StdioChild, StdioLaunchFuture, StdioLaunchSpec, StdioLauncher, StdioServerConfig,
};
use tether_store::Store;

use super::{McpRuntime, support::default_http_factory};
use crate::mcp_types::McpRuntimeError;
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};

/// Counts launch attempts and never starts a process.
struct CountingLauncher {
    launches: Arc<AtomicUsize>,
}

impl StdioLauncher for CountingLauncher {
    fn launch(&self, _spec: StdioLaunchSpec) -> StdioLaunchFuture {
        self.launches.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            let result: Result<Box<dyn StdioChild>, String> =
                Err("launch attempted in test".to_owned());
            result
        })
    }
}

/// Stores secrets unchanged. Tests never hold real secret values.
struct PassThroughPlatform;

impl SecretsPlatform for PassThroughPlatform {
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

struct Fixture {
    runtime: Arc<McpRuntime>,
    launches: Arc<AtomicUsize>,
    server_id: String,
    command: String,
    _temp: tempfile::TempDir,
}

/// Builds a manager with one stdio server whose launches are counted.
fn fixture_manager(root: &Path, server_id: &str, launches: &Arc<AtomicUsize>) -> Arc<McpManager> {
    McpManager::with_stdio_launcher(
        vec![McpServerDefinition {
            id: server_id.to_owned(),
            name: "local-tool".to_owned(),
            url: String::new(),
            enabled: true,
            headers: Vec::new(),
            url_secrets: Vec::new(),
            secrets_missing: false,
            stdio: Some(StdioServerConfig {
                name: "local-tool".to_owned(),
                command: "npx".to_owned(),
                args: vec!["server.js".to_owned()],
                env: Vec::new(),
                cwd: Some("/workspace".into()),
            }),
            tool_settings: Vec::new(),
            bearer: None,
        }],
        default_http_factory(),
        Arc::new(CountingLauncher {
            launches: Arc::clone(launches),
        }),
        Some(root.to_owned()),
    )
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("tether.db");
    let store = Store::open(&database).unwrap();
    let server = store
        .create_stdio_mcp_server("local-tool", "npx", r#"["server.js"]"#, true, 0)
        .unwrap();
    let launches = Arc::new(AtomicUsize::new(0));
    let manager = fixture_manager(temp.path(), &server.id, &launches);
    let vault = SecretVault::new(
        temp.path().join("secrets").display().to_string(),
        Arc::new(PassThroughPlatform),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let runtime = McpRuntime {
        database_path: database.display().to_string(),
        vault,
        manager,
        runtime,
        oauth_registry: Arc::new(crate::mcp::oauth_registry::OAuthRegistry::new()),
        oauth_http: Arc::new(tether_mcp::ReqwestOAuthHttp::new().unwrap()),
        oauth_factory: default_http_factory(),
    };
    let command = store_display_command(&runtime);
    Fixture {
        runtime: Arc::new(runtime),
        launches,
        server_id: server.id,
        command,
        _temp: temp,
    }
}

/// Reads the command text the settings screen shows for the server.
fn store_display_command(runtime: &McpRuntime) -> String {
    runtime
        .list_mcp_servers()
        .unwrap()
        .into_iter()
        .find_map(|server| server.display_command)
        .unwrap()
}

#[test]
fn stdio_test_without_confirmation_does_not_spawn() {
    let fixture = fixture();

    let result = fixture
        .runtime
        .test_mcp_server(&fixture.server_id, String::new());

    assert!(
        matches!(&result, Err(McpRuntimeError::ConfirmationRequired { command }) if *command == fixture.command),
        "{result:?}"
    );
    assert_eq!(fixture.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn stdio_test_with_matching_confirmation_spawns() {
    let fixture = fixture();

    let result = fixture
        .runtime
        .test_mcp_server(&fixture.server_id, fixture.command.clone());

    assert!(
        matches!(result, Err(McpRuntimeError::TestFailed { .. })),
        "{result:?}"
    );
    assert_eq!(fixture.launches.load(Ordering::SeqCst), 1);
}

#[test]
fn stdio_test_after_the_stored_command_changes_is_refused_without_spawning() {
    let fixture = fixture();
    let confirmed = fixture.command.clone();
    let mut store = Store::open(Path::new(&fixture.runtime.database_path)).unwrap();
    store
        .replace_mcp_server_env(
            &fixture.server_id,
            &[("API_TOKEN".to_owned(), "mcp-env-test-0".to_owned())],
        )
        .unwrap();
    let changed = store_display_command(&fixture.runtime);
    assert_ne!(confirmed, changed);
    assert!(changed.contains("API_TOKEN"), "{changed}");

    let result = fixture
        .runtime
        .test_mcp_server(&fixture.server_id, confirmed);

    assert!(
        matches!(&result, Err(McpRuntimeError::ConfirmationRequired { command }) if *command == changed),
        "{result:?}"
    );
    assert_eq!(fixture.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn stdio_refresh_requires_the_exact_command() {
    let fixture = fixture();

    let refused = fixture
        .runtime
        .refresh_mcp_tools(&fixture.server_id, String::new());
    assert!(
        matches!(refused, Err(McpRuntimeError::ConfirmationRequired { .. })),
        "{refused:?}"
    );
    assert_eq!(fixture.launches.load(Ordering::SeqCst), 0);

    let confirmed = fixture
        .runtime
        .refresh_mcp_tools(&fixture.server_id, fixture.command.clone());
    assert!(
        matches!(confirmed, Err(McpRuntimeError::TestFailed { .. })),
        "{confirmed:?}"
    );
    assert_eq!(fixture.launches.load(Ordering::SeqCst), 1);
}
