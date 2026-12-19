use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::mcp::{McpRuntime, McpServerUpdateInput, definition_from_store};
use crate::mcp_live::{apply_update, register, registry_count, test_next_sequence};
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};
use tether_engine::{McpManager, McpTransportFactory};
use tether_mcp::{BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport};
use tether_store::Store;
use tokio_util::sync::CancellationToken;

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(&self, wrapped: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct ScriptedTransport {
    pending: bool,
    initializes: Arc<AtomicUsize>,
    closes: Arc<AtomicUsize>,
}

impl McpTransport for ScriptedTransport {
    fn post(&self, request: HttpPost) -> tether_mcp::TransportFuture {
        if self.pending {
            return Box::pin(std::future::pending());
        }
        let body = String::from_utf8_lossy(&request.body);
        if body.contains("initialize") {
            self.initializes.fetch_add(1, Ordering::Relaxed);
        }
        let reply = if body.contains("initialize") {
            json_reply(
                &serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "result": {"protocolVersion": "2025-06-18"}
                }),
                vec![("mcp-session-id".into(), "session-1".into())],
            )
        } else if body.contains("tools/list") {
            json_reply(
                &serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "result": {"tools": [{"name": "read", "inputSchema": {"type": "object"}}]}
                }),
                Vec::new(),
            )
        } else {
            empty_reply(202)
        };
        Box::pin(async move { Ok(reply) })
    }

    fn delete(&self, _: HttpDelete) -> tether_mcp::TransportFuture {
        self.closes.fetch_add(1, Ordering::Relaxed);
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

fn json_reply(value: &serde_json::Value, headers: Vec<(String, String)>) -> HttpReply {
    HttpReply {
        status: 200,
        headers,
        body: BodyStream::from_chunks(vec![serde_json::to_vec(value).unwrap()]),
    }
}

fn factory(
    urls: Arc<Mutex<Vec<String>>>,
    initializes: Arc<AtomicUsize>,
    closes: Arc<AtomicUsize>,
    pending: bool,
) -> McpTransportFactory {
    Arc::new(move |config| {
        urls.lock().unwrap().push(config.url.clone());
        Ok(Arc::new(ScriptedTransport {
            pending,
            initializes: Arc::clone(&initializes),
            closes: Arc::clone(&closes),
        }) as Arc<dyn McpTransport>)
    })
}

fn vault(dir: &Path) -> Arc<SecretVault> {
    SecretVault::new(
        dir.join("secrets").display().to_string(),
        Arc::new(PlainPlatform),
    )
}

fn setup_server(dir: &Path, url: &str) -> (PathBuf, Arc<SecretVault>, String) {
    let database = dir.join("tether.db");
    let store = Store::open(&database).unwrap();
    let server = store.create_mcp_server("docs", url, true, 1).unwrap();
    (database, vault(dir), server.id)
}

fn manager(
    database: &Path,
    vault: &SecretVault,
    id: &str,
    factory: McpTransportFactory,
) -> Arc<McpManager> {
    let store = Store::open(database).unwrap();
    let server = store.load_mcp_server(id).unwrap().unwrap();
    let definition = definition_from_store(&store, vault, &server).unwrap();
    let manager = McpManager::with_transport_factory(vec![definition], factory);
    register(database, &manager);
    manager
}

fn update(id: &str, url: &str) -> McpServerUpdateInput {
    McpServerUpdateInput {
        id: id.to_owned(),
        name: "docs".to_owned(),
        url: Some(url.to_owned()),
        command: None,
        args: None,
        headers: None,
        env: None,
        url_secrets: None,
    }
}

async fn wait_for_tools(manager: &McpManager, id: &str, urls: &Mutex<Vec<String>>, url: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        if manager.cached_tools(id).len() == 1
            && urls.lock().unwrap().iter().any(|saved| saved == url)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn runtime(database: &Path, vault: Arc<SecretVault>) -> Arc<McpRuntime> {
    McpRuntime::new(database.to_str().unwrap(), vault).unwrap()
}

async fn pending_refresh(manager: Arc<McpManager>, id: String) {
    drop(manager.refresh(&id, &CancellationToken::new()).await);
}

async fn wait_for_url(urls: Arc<Mutex<Vec<String>>>, wanted: &str) {
    loop {
        if urls.lock().unwrap().iter().any(|url| url == wanted) {
            return;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn update_reconnects_other_manager_to_new_url_and_restores_tools() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let urls = Arc::new(Mutex::new(Vec::new()));
    let a = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let b = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    b.refresh(&id, &CancellationToken::new()).await.unwrap();

    crate::mcp::update_mcp_server_async(
        database.to_str().unwrap(),
        &vault,
        &a,
        update(&id, "https://new.test/mcp"),
    )
    .await
    .unwrap();

    wait_for_tools(&b, &id, &urls, "https://new.test/mcp").await;
    assert_eq!(b.cached_tools(&id).len(), 1);
    assert!(
        urls.lock()
            .unwrap()
            .iter()
            .any(|url| url == "https://new.test/mcp")
    );
}

#[tokio::test]
async fn different_database_manager_is_not_touched() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(first.path(), "https://old.test/mcp");
    let (other_database, other_vault, other_id) =
        setup_server(second.path(), "https://other.test/mcp");
    let first_urls = Arc::new(Mutex::new(Vec::new()));
    let other_urls = Arc::new(Mutex::new(Vec::new()));
    let a = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&first_urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let other = manager(
        &other_database,
        &other_vault,
        &other_id,
        factory(
            Arc::clone(&other_urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    other
        .refresh(&other_id, &CancellationToken::new())
        .await
        .unwrap();
    let before = other_urls.lock().unwrap().clone();

    crate::mcp::update_mcp_server_async(
        database.to_str().unwrap(),
        &vault,
        &a,
        update(&id, "https://new.test/mcp"),
    )
    .await
    .unwrap();
    tokio::task::yield_now().await;

    assert_eq!(*other_urls.lock().unwrap(), before);
}

#[tokio::test]
async fn origin_manager_is_not_updated_a_second_time() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let urls = Arc::new(Mutex::new(Vec::new()));
    let initializes = Arc::new(AtomicUsize::new(0));
    let a = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&urls),
            Arc::clone(&initializes),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    a.refresh(&id, &CancellationToken::new()).await.unwrap();
    let before = initializes.load(Ordering::Relaxed);

    crate::mcp::update_mcp_server_async(
        database.to_str().unwrap(),
        &vault,
        &a,
        update(&id, "https://new.test/mcp"),
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;

    assert_eq!(initializes.load(Ordering::Relaxed), before);
}

#[test]
fn remove_mcp_server_removes_the_server_from_other_manager() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let b = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let settings = runtime(&database, Arc::clone(&vault));
    settings.remove_mcp_server(&id).unwrap();
    let poller = tokio::runtime::Runtime::new().unwrap();
    poller.block_on(wait_for_status(&b, &id, None));

    assert!(b.status(&id).is_none());
}

#[test]
fn disabling_on_settings_marks_other_manager_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let b = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let settings = runtime(&database, Arc::clone(&vault));
    settings.set_mcp_server_enabled(&id, false).unwrap();
    let poller = tokio::runtime::Runtime::new().unwrap();
    poller.block_on(wait_for_status(
        &b,
        &id,
        Some(tether_engine::McpServerStatus::Disabled),
    ));

    assert_eq!(
        b.status(&id),
        Some(tether_engine::McpServerStatus::Disabled)
    );
}

#[test]
fn register_prunes_a_dropped_manager() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("tether.db");
    let first = McpManager::with_transport_factory(
        Vec::new(),
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    register(&database, &first);
    drop(first);
    let second = McpManager::with_transport_factory(
        Vec::new(),
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    register(&database, &second);

    assert_eq!(registry_count(&database), 1);
}

#[tokio::test]
async fn update_does_not_wait_for_a_busy_other_manager() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let a = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let b = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            true,
        ),
    );
    let busy = tokio::spawn(pending_refresh(Arc::clone(&b), id.clone()));
    tokio::task::yield_now().await;

    let result = tokio::time::timeout(
        Duration::from_secs(2),
        crate::mcp::update_mcp_server_async(
            database.to_str().unwrap(),
            &vault,
            &a,
            update(&id, "https://new.test/mcp"),
        ),
    )
    .await;
    busy.abort();

    assert!(result.is_ok());
}

#[tokio::test]
async fn update_reaches_a_manager_after_its_slot_is_released() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let a = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let b_urls = Arc::new(Mutex::new(Vec::new()));
    let b = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&b_urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            true,
        ),
    );
    let busy = tokio::spawn(pending_refresh(Arc::clone(&b), id.clone()));
    tokio::task::yield_now().await;

    crate::mcp::update_mcp_server_async(
        database.to_str().unwrap(),
        &vault,
        &a,
        update(&id, "https://new.test/mcp"),
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    busy.abort();

    let reached = tokio::time::timeout(
        Duration::from_secs(2),
        wait_for_url(Arc::clone(&b_urls), "https://new.test/mcp"),
    )
    .await;
    assert!(reached.is_ok());
}

#[tokio::test]
async fn an_older_live_update_is_skipped_after_a_newer_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let urls = Arc::new(Mutex::new(Vec::new()));
    let manager = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::clone(&urls),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let store = Store::open(&database).unwrap();
    let old_record = store.load_mcp_server(&id).unwrap().unwrap();
    let old_definition = definition_from_store(&store, &vault, &old_record).unwrap();
    let mut new_record = old_record;
    new_record.url = "https://new.test/mcp".to_owned();
    let new_definition = definition_from_store(&store, &vault, &new_record).unwrap();
    let old_sequence = test_next_sequence(&database, &id);
    let new_sequence = test_next_sequence(&database, &id);

    apply_update(
        Arc::clone(&manager),
        &database,
        id.clone(),
        Some(new_definition),
        new_sequence,
    )
    .await;
    apply_update(manager, &database, id, Some(old_definition), old_sequence).await;

    assert_eq!(
        urls.lock().unwrap().last().map(String::as_str),
        Some("https://new.test/mcp")
    );
}

#[test]
fn one_manager_failure_does_not_stop_a_healthy_manager() {
    let dir = tempfile::tempdir().unwrap();
    let (database, vault, id) = setup_server(dir.path(), "https://old.test/mcp");
    let failing = McpManager::with_transport_factory(
        Vec::new(),
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    register(&database, &failing);
    let healthy = manager(
        &database,
        &vault,
        &id,
        factory(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            false,
        ),
    );
    let settings = runtime(&database, Arc::clone(&vault));
    settings.remove_mcp_server(&id).unwrap();
    let poller = tokio::runtime::Runtime::new().unwrap();
    poller.block_on(wait_for_status(&healthy, &id, None));

    assert!(healthy.status(&id).is_none());
}

async fn wait_for_status(
    manager: &McpManager,
    id: &str,
    expected: Option<tether_engine::McpServerStatus>,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline && manager.status(id) != expected {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
