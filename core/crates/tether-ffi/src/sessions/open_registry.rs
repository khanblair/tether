use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use tether_types::SessionId;

static OPEN_SESSIONS: LazyLock<Mutex<HashMap<SessionId, usize>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn register(session_id: &SessionId) {
    let mut sessions = OPEN_SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *sessions.entry(session_id.clone()).or_default() += 1;
}

pub(super) fn unregister(session_id: &SessionId) {
    let mut sessions = OPEN_SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(count) = sessions.get_mut(session_id) else {
        return;
    };
    if *count == 1 {
        sessions.remove(session_id);
    } else {
        *count -= 1;
    }
}

pub(super) fn snapshot() -> Vec<SessionId> {
    OPEN_SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .keys()
        .cloned()
        .collect()
}

impl Drop for super::SessionRuntime {
    fn drop(&mut self) {
        let session_ids = self
            .runners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        for session_id in session_ids {
            unregister(&session_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_session_open_until_each_holder_unregisters() {
        let session_id = SessionId::new("open-registry-count-test");
        register(&session_id);
        register(&session_id);

        assert!(snapshot().contains(&session_id));
        unregister(&session_id);
        assert!(snapshot().contains(&session_id));
        unregister(&session_id);
        assert!(!snapshot().contains(&session_id));
    }
}
