//! Propagates saved MCP changes to open managers.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use tether_engine::McpManager;
use tether_store::{McpServerRecord, Store};
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::mcp::definition_from_store;
use crate::mcp_import::McpImportResult;
use crate::mcp_import_parse::ParsedServer;

struct Entry {
    database_path: PathBuf,
    manager: Weak<McpManager>,
}

static REGISTRY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn database_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

pub(crate) fn register(database_path: &Path, manager: &Arc<McpManager>) {
    let Ok(mut entries) = REGISTRY.lock() else {
        return;
    };
    entries.retain(|entry| entry.manager.strong_count() > 0);
    entries.push(Entry {
        database_path: database_key(database_path),
        manager: Arc::downgrade(manager),
    });
}

fn saved_record(database_path: &Path, id: &str) -> Option<(Store, Option<McpServerRecord>)> {
    let store = Store::open(database_path).ok()?;
    let record = store.load_mcp_server(id).ok()?;
    Some((store, record))
}

fn live_managers(database_path: &Path, origin: Option<&Arc<McpManager>>) -> Vec<Arc<McpManager>> {
    let key = database_key(database_path);
    let Ok(mut entries) = REGISTRY.lock() else {
        return Vec::new();
    };
    let mut managers = Vec::new();
    entries.retain(|entry| {
        let Some(manager) = entry.manager.upgrade() else {
            return false;
        };
        if entry.database_path == key && !origin.is_some_and(|item| Arc::ptr_eq(item, &manager)) {
            managers.push(manager);
        }
        true
    });
    managers
}

async fn sync_manager(
    manager: Arc<McpManager>,
    id: String,
    definition: Option<tether_engine::McpServerDefinition>,
) {
    let Some(definition) = definition else {
        drop(tokio::time::timeout(Duration::from_secs(5), manager.remove(&id)).await);
        return;
    };
    let should_refresh = definition.enabled && definition.stdio.is_none();
    let upserted = tokio::time::timeout(Duration::from_secs(5), manager.upsert(definition)).await;
    if !matches!(upserted, Ok(Ok(()))) || !should_refresh {
        return;
    }
    drop(
        tokio::time::timeout(
            Duration::from_secs(15),
            manager.refresh(&id, &CancellationToken::new()),
        )
        .await,
    );
}

fn manager_updates(
    managers: Vec<Arc<McpManager>>,
    store: &Store,
    record: Option<&McpServerRecord>,
    vault: &SecretVault,
) -> Option<Vec<(Arc<McpManager>, Option<tether_engine::McpServerDefinition>)>> {
    managers
        .into_iter()
        .map(|manager| {
            let definition = match record {
                Some(server) => Some(definition_from_store(store, vault, server).ok()?),
                None => None,
            };
            Some((manager, definition))
        })
        .collect()
}

pub(crate) fn sync_server(
    database_path: &Path,
    vault: &SecretVault,
    id: &str,
    origin: Option<&Arc<McpManager>>,
) {
    let Some((store, record)) = saved_record(database_path, id) else {
        return;
    };
    let managers = live_managers(database_path, origin);
    if managers.is_empty() || Handle::try_current().is_err() {
        return;
    }
    let Some(updates) = manager_updates(managers, &store, record.as_ref(), vault) else {
        return;
    };
    let id = id.to_owned();
    drop(tokio::spawn(async move {
        for (manager, definition) in updates {
            sync_manager(manager, id.clone(), definition).await;
        }
    }));
}

pub(crate) fn failed_import_result(server: &ParsedServer, problem: String) -> McpImportResult {
    McpImportResult {
        name: server.name.clone(),
        server_id: None,
        problem: Some(problem),
    }
}

#[cfg(test)]
pub(crate) fn registry_count(database_path: &Path) -> usize {
    let key = database_key(database_path);
    let Ok(mut entries) = REGISTRY.lock() else {
        return 0;
    };
    entries.retain(|entry| entry.manager.strong_count() > 0);
    entries
        .iter()
        .filter(|entry| entry.database_path == key)
        .count()
}
