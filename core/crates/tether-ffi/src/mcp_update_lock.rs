//! Per-server locks for MCP updates.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

type UpdateLocks = HashMap<(PathBuf, String), Arc<tokio::sync::Mutex<()>>>;

static LOCKS: LazyLock<Mutex<UpdateLocks>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn database_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

pub(crate) async fn lock(database_path: &Path, id: &str) -> tokio::sync::OwnedMutexGuard<()> {
    let key = (database_key(database_path), id.to_owned());
    let mutex = {
        let mut locks = match LOCKS.lock() {
            Ok(locks) => locks,
            Err(poisoned) => poisoned.into_inner(),
        };
        Arc::clone(
            locks
                .entry(key)
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
        )
    };
    mutex.lock_owned().await
}

#[cfg(test)]
use tokio::sync::Notify;

#[cfg(test)]
struct Pause {
    server_id: String,
    update_name: String,
    reached: Arc<Notify>,
    release: Arc<Notify>,
}

#[cfg(test)]
static PAUSE: Mutex<Option<Pause>> = Mutex::new(None);

#[cfg(test)]
pub(crate) fn install_pause(
    server_id: &str,
    update_name: &str,
    reached: Arc<Notify>,
    release: Arc<Notify>,
) {
    let mut pause = match PAUSE.lock() {
        Ok(pause) => pause,
        Err(poisoned) => poisoned.into_inner(),
    };
    *pause = Some(Pause {
        server_id: server_id.to_owned(),
        update_name: update_name.to_owned(),
        reached,
        release,
    });
}

#[cfg(test)]
pub(crate) fn clear_pause() {
    let mut pause = match PAUSE.lock() {
        Ok(pause) => pause,
        Err(poisoned) => poisoned.into_inner(),
    };
    *pause = None;
}

#[cfg(test)]
pub(crate) async fn pause_before_transaction(server_id: &str, update_name: &str) {
    let Some((reached, release)) = (match PAUSE.lock() {
        Ok(pause) => pause,
        Err(poisoned) => poisoned.into_inner(),
    })
    .as_ref()
    .filter(|pause| pause.server_id == server_id && pause.update_name == update_name)
    .map(|pause| (Arc::clone(&pause.reached), Arc::clone(&pause.release))) else {
        return;
    };
    reached.notify_one();
    release.notified().await;
}
