#[allow(clippy::wildcard_imports)]
use super::*;
use std::sync::MutexGuard;
use std::time::{SystemTime, UNIX_EPOCH};

use tether_connectors::LinkedChats;

pub(super) struct StoreLinks<'a> {
    pub(super) store: &'a Store,
    pub(super) kind: ConnectorKind,
}

impl LinkedChats for StoreLinks<'_> {
    fn is_linked(&self, chat: &tether_connectors::ChatId) -> bool {
        self.store
            .is_linked(self.kind.id(), &chat.0)
            .unwrap_or(false)
    }
}

pub(super) fn action_view(action: RouteAction) -> Option<ConnectorActionView> {
    match action {
        RouteAction::StartTask {
            chat,
            project,
            task,
        } => Some(ConnectorActionView::StartTask {
            chat_id: chat.0,
            project,
            task,
        }),
        RouteAction::Approve { token } => Some(ConnectorActionView::Approve { token }),
        RouteAction::Deny { token } => Some(ConnectorActionView::Deny { token }),
        RouteAction::Stop { chat } => Some(ConnectorActionView::Stop { chat_id: chat.0 }),
        RouteAction::ListProjects { chat } => {
            Some(ConnectorActionView::ListProjects { chat_id: chat.0 })
        }
        RouteAction::Status { chat } => Some(ConnectorActionView::Status { chat_id: chat.0 }),
        RouteAction::Reply(_) | RouteAction::Paired { .. } | RouteAction::Ignore => None,
    }
}

pub(super) fn event_action_id(event: &Inbound) -> Option<String> {
    match event {
        Inbound::Action { action_id, .. } => Some(action_id.clone()),
        Inbound::Message { .. } => None,
    }
}

pub(super) fn expire_pending(state: &mut RuntimeState) {
    expire_pending_where(state, |_| true);
}

pub(super) fn expire_expired(state: &mut RuntimeState, now: u64) {
    expire_pending_where(state, |pending| pending.expires_at_ms <= now);
}

pub(super) fn expire_pending_where(
    state: &mut RuntimeState,
    mut should_expire: impl FnMut(&PendingApproval) -> bool,
) {
    let tokens = state
        .pending
        .iter()
        .filter(|(_, pending)| should_expire(pending))
        .map(|(token, _)| token.clone())
        .collect::<Vec<_>>();
    for token in tokens {
        state.pending.remove(&token);
        state.router.expire_approval(&token);
    }
}

pub(super) fn map_connector_error(error: &ConnectorError) -> ConnectorRuntimeError {
    match error {
        ConnectorError::InvalidCredentials => ConnectorRuntimeError::InvalidCredentials,
        ConnectorError::Conflict => ConnectorRuntimeError::Conflict,
        ConnectorError::Offline => ConnectorRuntimeError::NoNetwork,
        ConnectorError::Protocol(_) => ConnectorRuntimeError::Protocol,
        ConnectorError::RateLimited { .. } => ConnectorRuntimeError::RateLimited,
        ConnectorError::Cancelled => ConnectorRuntimeError::Cancelled,
    }
}

pub(super) fn map_connector_error_kind(error: &ConnectorError) -> ConnectorErrorKindView {
    match error {
        ConnectorError::InvalidCredentials => ConnectorErrorKindView::BadToken,
        ConnectorError::Conflict => ConnectorErrorKindView::Conflict,
        ConnectorError::Offline => ConnectorErrorKindView::NoNetwork,
        ConnectorError::RateLimited { .. }
        | ConnectorError::Protocol(_)
        | ConnectorError::Cancelled => ConnectorErrorKindView::Other,
    }
}

pub(super) fn now_ms_u64() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            duration.as_millis().try_into().unwrap_or(u64::MAX)
        })
}

pub(super) fn now_ms() -> i64 {
    saturating_i64(now_ms_u64())
}

pub(super) fn saturating_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(super) fn cut_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

pub(super) trait RecoverMutex<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T>;
}

impl<T> RecoverMutex<T> for Mutex<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T> {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
