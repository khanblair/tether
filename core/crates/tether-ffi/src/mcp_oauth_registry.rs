use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tether_mcp::PendingSignIn;
use tokio_util::sync::CancellationToken;

pub(crate) struct PendingOAuth {
    pub(crate) server_id: String,
    pub(crate) pending: PendingSignIn,
    pub(crate) order: u64,
}

pub(crate) struct OAuthRegistry {
    pending: Mutex<HashMap<String, PendingOAuth>>,
    active: Mutex<HashMap<String, CancellationToken>>,
    next_order: AtomicU64,
}

impl OAuthRegistry {
    pub(crate) fn new() -> Self {
        Self {
            pending: Mutex::new(HashMap::new()),
            active: Mutex::new(HashMap::new()),
            next_order: AtomicU64::new(1),
        }
    }

    pub(crate) fn insert(
        &self,
        id: String,
        server_id: String,
        pending: PendingSignIn,
    ) -> Option<PendingOAuth> {
        let order = self.next_order.fetch_add(1, Ordering::Relaxed);
        let mut entries = self.pending.lock().ok()?;
        let removed = if entries.len() >= 4 {
            entries
                .iter()
                .min_by_key(|(_, entry)| entry.order)
                .map(|(key, _)| key.clone())
                .and_then(|key| entries.remove(&key))
        } else {
            None
        };
        entries.insert(
            id,
            PendingOAuth {
                server_id,
                pending,
                order,
            },
        );
        removed
    }

    pub(crate) fn contains(&self, id: &str) -> bool {
        self.pending
            .lock()
            .is_ok_and(|pending| pending.contains_key(id))
    }

    pub(crate) fn start_wait(&self, id: &str) -> Option<(PendingOAuth, CancellationToken)> {
        let mut pending = self.pending.lock().ok()?;
        let entry = pending.remove(id)?;
        let mut active = self.active.lock().ok()?;
        let token = CancellationToken::new();
        if active.insert(id.to_owned(), token.clone()).is_some() {
            return None;
        }
        Some((entry, token))
    }

    pub(crate) fn cancel(&self, id: &str) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(id);
        }
        if let Ok(active) = self.active.lock()
            && let Some(token) = active.get(id)
        {
            token.cancel();
        }
    }

    pub(crate) fn finish_active(&self, id: &str) {
        if let Ok(mut active) = self.active.lock() {
            active.remove(id);
        }
    }

    #[cfg(test)]
    pub(crate) fn is_active(&self, id: &str) -> bool {
        self.active
            .lock()
            .is_ok_and(|active| active.contains_key(id))
    }
}

impl Default for OAuthRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn random_id() -> Option<String> {
    tether_mcp::random_hex_id()
}
