use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::{
    McpRuntime, McpSecretUpdate, McpServerUpdateInput, definition_from_store, status_text,
};
use crate::mcp::update_lock::{clear_pause, install_pause};
use crate::mcp_types::McpRuntimeError;
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};
use tether_engine::{McpManager, McpTransportFactory};
use tether_mcp::{BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport};
use tether_store::{McpServerHeaderRecord, Store};

pub(crate) struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(&self, wrapped: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

pub(crate) struct FailingPlatform {
    calls: AtomicUsize,
    fail_at: usize,
}

impl SecretsPlatform for FailingPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        if self.calls.fetch_add(1, Ordering::SeqCst) >= self.fail_at {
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

struct StatusTransport {
    status: u16,
    calls: AtomicUsize,
}

impl McpTransport for StatusTransport {
    fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let body = String::from_utf8_lossy(&request.body);
        let reply = if self.status != 200 && body.contains("tools/list") {
            empty_reply(self.status)
        } else if body.contains("initialize") {
            HttpReply {
                status: 200,
                headers: vec![("mcp-session-id".into(), "session-1".into())],
                body: BodyStream::from_chunks(vec![
                    br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#
                        .to_vec(),
                ]),
            }
        } else if body.contains("tools/list") {
            HttpReply {
                status: 200,
                headers: Vec::new(),
                body: BodyStream::from_chunks(vec![
                    br#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#.to_vec(),
                ]),
            }
        } else {
            empty_reply(202)
        };
        Box::pin(async move { Ok(reply) })
    }

    fn delete(&self, _request: HttpDelete) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}

pub(crate) fn factory(status: u16) -> McpTransportFactory {
    Arc::new(move |_| {
        Ok(Arc::new(StatusTransport {
            status,
            calls: AtomicUsize::new(0),
        }) as Arc<dyn McpTransport>)
    })
}

pub(crate) fn runtime(
    dir: &Path,
    platform: Arc<dyn SecretsPlatform>,
    factory: McpTransportFactory,
) -> Arc<McpRuntime> {
    let database = dir.join("tether.db");
    let vault = SecretVault::new(dir.join("secrets").display().to_string(), platform);
    Store::open(&database).unwrap();
    let manager = McpManager::with_transport_factory(Vec::new(), factory);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    Arc::new(McpRuntime {
        database_path: database.display().to_string(),
        vault,
        manager,
        runtime,
    })
}

fn runtime_from_store(
    dir: &Path,
    platform: Arc<dyn SecretsPlatform>,
    factory: McpTransportFactory,
) -> Arc<McpRuntime> {
    let database = dir.join("tether.db");
    let vault = SecretVault::new(dir.join("secrets").display().to_string(), platform);
    let store = Store::open(&database).unwrap();
    let definitions = store
        .list_mcp_servers()
        .unwrap()
        .into_iter()
        .map(|server| definition_from_store(&store, &vault, &server).unwrap())
        .collect();
    let manager = McpManager::with_transport_factory(definitions, factory);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    Arc::new(McpRuntime {
        database_path: database.display().to_string(),
        vault,
        manager,
        runtime,
    })
}

pub(crate) fn add_http(runtime: &McpRuntime, name: &str) -> String {
    runtime
        .add_mcp_server(name, "https://example.test/mcp", Vec::new(), Vec::new())
        .unwrap()
}

pub(crate) fn update(id: &str, name: &str) -> McpServerUpdateInput {
    McpServerUpdateInput {
        id: id.into(),
        name: name.into(),
        url: None,
        command: None,
        args: None,
        headers: None,
        env: None,
        url_secrets: None,
    }
}

async fn wait_for_new_header(database: &Path, id: &str, old_reference: &str) {
    loop {
        let reference = Store::open(database)
            .unwrap()
            .mcp_server_headers(id)
            .unwrap()
            .remove(0)
            .secret_ref;
        if reference != old_reference {
            return;
        }
        tokio::task::yield_now().await;
    }
}

#[test]
fn update_renames_a_server_and_changes_its_url() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");

    let mut rename = update(&id, "renamed");
    rename.url = Some("https://new.test/mcp".into());
    runtime.update_mcp_server(rename).unwrap();

    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.name, "renamed");
    assert_eq!(view.url, "https://new.test/mcp");
}

#[test]
fn update_replaces_a_header_and_deletes_the_old_vault_entry() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp",
            vec![crate::mcp_types::McpHeaderInput {
                name: "Authorization".into(),
                value: "old".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let old = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0)
        .secret_ref;

    let mut change = update(&id, "docs");
    change.headers = Some(vec![McpSecretUpdate {
        name: "Authorization".into(),
        value: Some("new".into()),
    }]);
    runtime.update_mcp_server(change).unwrap();
    let new = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0)
        .secret_ref;

    assert_ne!(old, new);
    assert_eq!(runtime.vault.reveal(&old).unwrap(), None);
    assert_eq!(runtime.vault.reveal(&new).unwrap(), Some("new".into()));
}

fn concurrent_fixture(
    dir: &Path,
) -> (
    std::path::PathBuf,
    Arc<SecretVault>,
    String,
    Arc<McpManager>,
    Arc<McpManager>,
    String,
) {
    let database = dir.join("tether.db");
    let vault = SecretVault::new(
        dir.join("secrets").display().to_string(),
        Arc::new(PlainPlatform),
    );
    let mut store = Store::open(&database).unwrap();
    let server = store
        .create_mcp_server("docs", "https://example.test/mcp", true, 1)
        .unwrap();
    vault.put("mcp-initial", "old").unwrap();
    store
        .replace_mcp_server_headers(
            &server.id,
            &[("Authorization".into(), "mcp-initial".into())],
        )
        .unwrap();
    let id = server.id;
    let server = store.load_mcp_server(&id).unwrap().unwrap();
    let first = definition_from_store(&store, &vault, &server).unwrap();
    let second = definition_from_store(&store, &vault, &server).unwrap();
    let first_manager = McpManager::with_transport_factory(vec![first], factory(200));
    let second_manager = McpManager::with_transport_factory(vec![second], factory(200));
    let old_reference = store.mcp_server_headers(&id).unwrap().remove(0).secret_ref;
    (
        database,
        vault,
        id,
        first_manager,
        second_manager,
        old_reference,
    )
}

fn spawn_update(
    database: &Path,
    vault: &Arc<SecretVault>,
    manager: &Arc<McpManager>,
    update: McpServerUpdateInput,
) -> tokio::task::JoinHandle<Result<(), McpRuntimeError>> {
    let database_path = database.to_str().unwrap().to_owned();
    let vault = Arc::clone(vault);
    let manager = Arc::clone(manager);
    tokio::spawn(async move {
        super::update_mcp_server_async(&database_path, &vault, &manager, update).await
    })
}

#[tokio::test]
async fn concurrent_rename_and_rotation_keep_the_rotated_secret() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id, first_manager, second_manager, old_reference) =
        concurrent_fixture(dir.path());
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    install_pause(&id, "renamed", Arc::clone(&reached), Arc::clone(&release));

    let rename_task = spawn_update(&database, &vault, &first_manager, update(&id, "renamed"));
    reached.notified().await;
    let mut rotate = update(&id, "docs");
    rotate.headers = Some(vec![McpSecretUpdate {
        name: "Authorization".into(),
        value: Some("rotated".into()),
    }]);
    let rotate_task = spawn_update(&database, &vault, &second_manager, rotate);
    let rotation_finished_first = tokio::time::timeout(
        Duration::from_secs(2),
        wait_for_new_header(&database, &id, &old_reference),
    )
    .await
    .is_ok();
    assert!(!rotation_finished_first);
    release.notify_one();

    let (rename_result, rotate_result) = tokio::join!(rename_task, rotate_task);
    clear_pause();
    rename_result.unwrap().unwrap();
    rotate_result.unwrap().unwrap();

    let row = Store::open(&database)
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0);
    assert_ne!(row.secret_ref, old_reference);
    assert_eq!(
        vault.reveal(&row.secret_ref).unwrap(),
        Some("rotated".into())
    );
}

#[test]
fn update_with_none_keeps_a_saved_secret() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp",
            vec![crate::mcp_types::McpHeaderInput {
                name: "Authorization".into(),
                value: "saved".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let old = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0)
        .secret_ref;

    let mut keep = update(&id, "docs");
    keep.headers = Some(vec![McpSecretUpdate {
        name: "Authorization".into(),
        value: None,
    }]);
    runtime.update_mcp_server(keep).unwrap();

    let row = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0);
    assert_eq!(row.secret_ref, old);
    assert_eq!(runtime.vault.reveal(&old).unwrap(), Some("saved".into()));
}

#[test]
fn none_for_a_new_secret_slot_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let mut input = update(&id, "docs");
    input.headers = Some(vec![McpSecretUpdate {
        name: "Authorization".into(),
        value: None,
    }]);

    assert!(matches!(
        runtime.update_mcp_server(input),
        Err(McpRuntimeError::SecretMissing)
    ));
}

#[test]
fn removing_a_header_deletes_its_saved_reference() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp",
            vec![crate::mcp_types::McpHeaderInput {
                name: "Authorization".into(),
                value: "saved".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let old = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0)
        .secret_ref;
    let mut remove = update(&id, "docs");
    remove.headers = Some(Vec::new());

    runtime.update_mcp_server(remove).unwrap();

    assert_eq!(
        Store::open(Path::new(&runtime.database_path))
            .unwrap()
            .mcp_server_headers(&id)
            .unwrap()
            .clone(),
        Vec::<McpServerHeaderRecord>::new()
    );
    assert_eq!(runtime.vault.reveal(&old).unwrap(), None);
}

#[test]
fn update_can_add_a_url_placeholder_and_value() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let mut input = update(&id, "docs");
    input.url = Some("https://example.test/mcp/${TOKEN}".into());
    input.url_secrets = Some(vec![McpSecretUpdate {
        name: "TOKEN".into(),
        value: Some("secret-value".into()),
    }]);

    runtime.update_mcp_server(input).unwrap();

    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.url, "https://example.test/mcp/${TOKEN}");
    assert_eq!(view.url_secret_names, vec!["TOKEN"]);
}

#[test]
fn a_url_placeholder_without_a_matching_value_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let mut input = update(&id, "docs");
    input.url = Some("https://example.test/mcp/${TOKEN}".into());

    assert!(matches!(
        runtime.update_mcp_server(input),
        Err(McpRuntimeError::UrlSecretMismatch)
    ));
}

#[test]
fn a_name_clash_leaves_the_original_server_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let first = add_http(&runtime, "docs");
    add_http(&runtime, "other");
    let mut input = update(&first, "other");
    input.url = Some("https://changed.test/mcp".into());

    assert!(matches!(
        runtime.update_mcp_server(input),
        Err(McpRuntimeError::NameTaken)
    ));
    let view = runtime
        .list_mcp_servers()
        .unwrap()
        .into_iter()
        .find(|view| view.id == first)
        .unwrap();
    assert_eq!(view.name, "docs");
    assert_eq!(view.url, "https://example.test/mcp");
}

fn seed_two_headers(dir: &Path) -> String {
    let initial = runtime(dir, Arc::new(PlainPlatform), factory(200));
    let id = initial
        .add_mcp_server(
            "docs",
            "https://old.test/mcp",
            vec![
                crate::mcp_types::McpHeaderInput {
                    name: "X-One".into(),
                    value: "old-one".into(),
                },
                crate::mcp_types::McpHeaderInput {
                    name: "X-Two".into(),
                    value: "old-two".into(),
                },
            ],
            Vec::new(),
        )
        .unwrap();
    drop(initial);
    id
}

fn changed_headers() -> Vec<McpSecretUpdate> {
    vec![
        McpSecretUpdate {
            name: "X-One".into(),
            value: Some("new-one".into()),
        },
        McpSecretUpdate {
            name: "X-Two".into(),
            value: Some("new-two".into()),
        },
    ]
}

#[test]
fn failed_vault_write_keeps_the_old_config_and_old_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let id = seed_two_headers(dir.path());
    let failing = runtime(
        dir.path(),
        Arc::new(FailingPlatform {
            calls: AtomicUsize::new(0),
            fail_at: 1,
        }),
        factory(200),
    );
    let old_rows = Store::open(Path::new(&failing.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap();
    let mut input = update(&id, "changed");
    input.url = Some("https://new.test/mcp".into());
    input.headers = Some(changed_headers());

    assert!(matches!(
        failing.update_mcp_server(input),
        Err(McpRuntimeError::Unavailable)
    ));
    let store = Store::open(Path::new(&failing.database_path)).unwrap();
    let saved = store.load_mcp_server(&id).unwrap().unwrap();
    assert_eq!(saved.name, "docs");
    assert_eq!(saved.url, "https://old.test/mcp");
    assert_eq!(store.mcp_server_headers(&id).unwrap(), old_rows);
    assert_eq!(
        failing.vault.reveal(&old_rows[0].secret_ref).unwrap(),
        Some("old-one".into())
    );
    assert_eq!(
        failing.vault.reveal(&old_rows[1].secret_ref).unwrap(),
        Some("old-two".into())
    );
}

#[test]
fn update_refuses_transport_changes_in_both_directions() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let http_id = add_http(&runtime, "remote");
    let mut http_to_stdio = update(&http_id, "remote");
    http_to_stdio.command = Some("server".into());
    assert!(matches!(
        runtime.update_mcp_server(http_to_stdio),
        Err(McpRuntimeError::TransportChange)
    ));

    let stdio_id = runtime
        .add_stdio_mcp_server("local", "server", Vec::new(), Vec::new())
        .unwrap();
    let mut stdio_to_http = update(&stdio_id, "local");
    stdio_to_http.url = Some("https://example.test/mcp".into());
    assert!(matches!(
        runtime.update_mcp_server(stdio_to_http),
        Err(McpRuntimeError::TransportChange)
    ));
}

#[test]
fn update_keeps_enabled_and_tool_settings() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    runtime.set_mcp_server_enabled(&id, false).unwrap();
    runtime
        .set_mcp_tool(&id, "read".into(), false, "auto")
        .unwrap();

    runtime.update_mcp_server(update(&id, "renamed")).unwrap();

    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert!(!view.enabled);
    let setting = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_tool_settings(&id)
        .unwrap()
        .remove(0);
    assert!(!setting.enabled);
    assert_eq!(setting.approval, "auto");
}

#[test]
fn update_of_an_unknown_server_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));

    assert!(matches!(
        runtime.update_mcp_server(update("missing", "docs")),
        Err(McpRuntimeError::NotFound)
    ));
}

#[test]
fn changed_stdio_command_requires_new_confirmation_for_test_and_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_stdio_mcp_server("local", "old-command", vec!["--one".into()], Vec::new())
        .unwrap();
    let old_command = runtime
        .list_mcp_servers()
        .unwrap()
        .remove(0)
        .display_command
        .unwrap();
    let mut input = update(&id, "local");
    input.command = Some("new-command".into());
    runtime.update_mcp_server(input).unwrap();
    let result = runtime.test_mcp_server(&id, old_command.clone());
    let refresh = runtime.refresh_mcp_tools(&id, old_command);

    assert!(matches!(
        result,
        Err(McpRuntimeError::ConfirmationRequired { .. })
    ));
    assert!(matches!(
        refresh,
        Err(McpRuntimeError::ConfirmationRequired { .. })
    ));
}

#[test]
fn url_secret_is_hidden_from_views_errors_and_status_text() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = add_http(&runtime, "docs");
    let mut input = update(&id, "docs");
    input.url = Some("https://example.test/mcp/${TOKEN}".into());
    input.url_secrets = Some(vec![McpSecretUpdate {
        name: "TOKEN".into(),
        value: Some("url-secret-value".into()),
    }]);
    runtime.update_mcp_server(input).unwrap();

    let view = runtime.list_mcp_servers().unwrap().remove(0);
    assert_eq!(view.url_secret_names, vec!["TOKEN"]);
    assert_eq!(view.url, "https://example.test/mcp/${TOKEN}");
    assert!(!format!("{view:?}").contains("url-secret-value"));
    assert!(
        !status_text(&tether_engine::McpServerStatus::Failed(
            "url-secret-value".into()
        ))
        .contains("url-secret-value")
    );
    assert!(
        !McpRuntimeError::Unauthorized
            .to_string()
            .contains("url-secret-value")
    );
}

#[test]
fn removing_a_server_deletes_url_secret_vault_entries() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp/${TOKEN}",
            Vec::new(),
            vec![crate::mcp_types::McpUrlSecretInput {
                name: "TOKEN".into(),
                value: "value".into(),
            }],
        )
        .unwrap();
    let row = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_url_secrets(&id)
        .unwrap()
        .remove(0);

    runtime.remove_mcp_server(&id).unwrap();

    assert_eq!(runtime.vault.reveal(&row.secret_ref).unwrap(), None);
}

#[test]
fn missing_vault_entry_fails_only_that_server_and_listing_stays_safe() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    let missing = store
        .create_mcp_server("missing", "https://missing.test", true, 1)
        .unwrap();
    store
        .replace_mcp_server_headers(
            &missing.id,
            &[("Authorization".into(), "mcp-missing".into())],
        )
        .unwrap();
    let working = store
        .create_mcp_server("working", "https://working.test", true, 2)
        .unwrap();
    store
        .replace_mcp_server_headers(
            &working.id,
            &[("Authorization".into(), "mcp-working".into())],
        )
        .unwrap();
    let platform = Arc::new(PlainPlatform);
    let vault = SecretVault::new(dir.path().join("secrets").display().to_string(), platform);
    vault.put("mcp-working", "saved").unwrap();
    drop(vault);
    let runtime = runtime_from_store(dir.path(), Arc::new(PlainPlatform), factory(200));

    let views = runtime.list_mcp_servers().unwrap();
    assert_eq!(views.len(), 2);
    assert!(views.iter().any(|view| view.id == missing.id));
    assert!(matches!(
        runtime.test_mcp_server(&missing.id, String::new()),
        Err(McpRuntimeError::SecretMissing)
    ));
    assert!(matches!(
        runtime.test_mcp_server(&working.id, String::new()),
        Ok(0)
    ));
}

#[test]
fn http_401_and_403_map_to_unauthorized() {
    for status in [401, 403] {
        let dir = tempfile::tempdir().unwrap();
        let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(status));
        let id = add_http(&runtime, "docs");

        assert!(matches!(
            runtime.test_mcp_server(&id, String::new()),
            Err(McpRuntimeError::Unauthorized)
        ));
    }
}

#[test]
fn update_keeps_a_saved_header_when_the_case_differs() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(200));
    let id = runtime
        .add_mcp_server(
            "docs",
            "https://example.test/mcp",
            vec![crate::mcp_types::McpHeaderInput {
                name: "Authorization".into(),
                value: "saved".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let old = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0)
        .secret_ref;

    let mut keep = update(&id, "docs");
    keep.headers = Some(vec![McpSecretUpdate {
        name: "authorization".into(),
        value: None,
    }]);
    runtime.update_mcp_server(keep).unwrap();

    let row = Store::open(Path::new(&runtime.database_path))
        .unwrap()
        .mcp_server_headers(&id)
        .unwrap()
        .remove(0);
    assert_eq!(row.header_name, "authorization");
    assert_eq!(row.secret_ref, old);
    assert_eq!(runtime.vault.reveal(&old).unwrap(), Some("saved".into()));
}
