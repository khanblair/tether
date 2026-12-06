//! UniFFI runtime for chat connectors.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tether_connectors::{
    ChatConnector, ChatId, ConnectorError, Inbound, MessageRef, Outbound, Pairing,
    PendingApprovalInfo, RouteAction, Router,
};
use tether_secrets::{Redactor, Secret};
use tether_store::Store;
use tokio_util::sync::CancellationToken;

use crate::SecretVault;
use crate::logging::vault_redactor;

#[path = "connectors_runtime_approvals.rs"]
mod connectors_runtime_approvals;
#[path = "connectors_runtime_kind.rs"]
mod connectors_runtime_kind;
#[path = "connectors_runtime_methods.rs"]
mod connectors_runtime_methods;
#[path = "connectors_runtime_support.rs"]
mod connectors_runtime_support;

use connectors_runtime_kind::{ConnectorFactory, ConnectorKind};
use connectors_runtime_support::{
    RecoverMutex, expire_pending, map_connector_error, now_ms, now_ms_u64,
};

const MAX_POLL_WAIT_MS: i64 = 50_000;
const PAIRING_LIFETIME_MS: u64 = 10 * 60 * 1_000;
const APPROVAL_LIFETIME_MS: u64 = 10 * 60 * 1_000;
const FIRST_BACKOFF_MS: u64 = 1_000;
const MAX_BACKOFF_MS: u64 = 60 * 1_000;
const OUTBOUND_LIMIT: usize = 3_500;

#[derive(Debug, thiserror::Error, uniffi::Error, Clone)]
pub enum ConnectorRuntimeError {
    #[error("The token was rejected")]
    InvalidCredentials,
    #[error("Another program is using this bot")]
    Conflict,
    #[error("No network")]
    NoNetwork,
    #[error("The connector response was invalid")]
    Protocol,
    #[error("The connector is rate limited")]
    RateLimited,
    #[error("Polling was cancelled")]
    Cancelled,
    #[error("The connector is not configured")]
    NotConfigured,
    #[error("Connector storage is unavailable")]
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct BotInfoView {
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct LinkedChatView {
    pub chat_id: String,
    pub label: String,
    pub paired_at_ms: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ConnectorErrorKindView {
    BadToken,
    Conflict,
    NoNetwork,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ConnectorStatusView {
    pub configured: bool,
    pub bot_name: Option<String>,
    pub linked_chats: Vec<LinkedChatView>,
    pub pairing_open_until_ms: Option<i64>,
    pub last_poll_ms: Option<i64>,
    pub last_error: Option<String>,
    pub last_error_kind: Option<ConnectorErrorKindView>,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ConnectorPendingApprovalView {
    pub title: String,
    pub tool: String,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ApprovalTargetView {
    pub session_id: String,
    pub tool_call_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum ConnectorActionView {
    StartTask {
        chat_id: String,
        project: String,
        task: String,
    },
    Approve {
        token: String,
    },
    Deny {
        token: String,
    },
    Stop {
        chat_id: String,
    },
    ListProjects {
        chat_id: String,
    },
    Status {
        chat_id: String,
    },
    Paired {
        chat_id: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct PollResult {
    pub actions: Vec<ConnectorActionView>,
    pub retry_in_ms: i64,
}

struct RuntimeState {
    connector: Option<Arc<dyn ChatConnector>>,
    connector_checked: bool,
    router: Router,
    pairing: Pairing,
    pending: HashMap<String, PendingApproval>,
    cursor: Option<String>,
    pairing_open_until_ms: Option<i64>,
    bot_name: Option<String>,
    last_poll_ms: Option<i64>,
    last_error: Option<String>,
    last_error_kind: Option<ConnectorErrorKindView>,
    stopped_error: Option<ConnectorRuntimeError>,
    backoff_ms: u64,
    cancel: CancellationToken,
}

#[derive(Clone)]
struct PendingApproval {
    chat: ChatId,
    message_ref: Option<MessageRef>,
    sent_text: String,
    title: String,
    tool: String,
    session_id: String,
    tool_call_id: String,
    expires_at_ms: u64,
}

struct ApprovalMessage {
    token: String,
    message: Outbound,
}

#[derive(Clone, Copy)]
struct ApprovalRequest<'a> {
    chat_id: &'a str,
    session_title: &'a str,
    tool: &'a str,
    target: &'a str,
    session_id: &'a str,
    tool_call_id: &'a str,
    now: u64,
}

type PollInputs = (Arc<dyn ChatConnector>, Option<String>, CancellationToken);

impl RuntimeState {
    fn new(connector: Option<Arc<dyn ChatConnector>>) -> Self {
        Self {
            connector_checked: connector.is_some(),
            connector,
            router: Router::new(),
            pairing: Pairing::default(),
            pending: HashMap::new(),
            cursor: None,
            pairing_open_until_ms: None,
            bot_name: None,
            last_poll_ms: None,
            last_error: None,
            last_error_kind: None,
            stopped_error: None,
            backoff_ms: FIRST_BACKOFF_MS,
            cancel: CancellationToken::new(),
        }
    }
}

/// Connector mutexes use the state then store order when both are needed.
#[derive(uniffi::Object)]
pub struct ConnectorRuntime {
    store: Mutex<Store>,
    vault: Arc<SecretVault>,
    kind: ConnectorKind,
    state: Mutex<RuntimeState>,
    redactor: Mutex<Redactor>,
    factory: ConnectorFactory,
    runtime: tokio::runtime::Runtime,
}

#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI exported methods receive owned values"
)]
#[expect(
    clippy::missing_errors_doc,
    reason = "UniFFI method errors use the exported error enum"
)]
impl ConnectorRuntime {
    #[uniffi::constructor]
    pub fn new(
        database_path: String,
        vault: Arc<SecretVault>,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        let kind = ConnectorKind::Telegram;
        Self::build(&database_path, vault, kind, None, kind.factory())
    }

    #[uniffi::constructor]
    pub fn discord(
        database_path: String,
        vault: Arc<SecretVault>,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        let kind = ConnectorKind::Discord;
        Self::build(&database_path, vault, kind, None, kind.factory())
    }

    /// Saves and checks a bot token before replacing the current token.
    pub fn save_token(&self, token: String) -> Result<BotInfoView, ConnectorRuntimeError> {
        let token = token.trim().to_owned();
        let connector = self.connector_for_token(&token)?;
        let info = self
            .runtime
            .block_on(connector.check(CancellationToken::new()))
            .map_err(|error| map_connector_error(&error))?;
        self.vault
            .put(self.kind.token_reference(), &token)
            .map_err(|_| ConnectorRuntimeError::Unavailable)?;
        self.redactor
            .lock_or_recover()
            .register(&Secret::from_text(&token));
        let mut state = self.state.lock_or_recover();
        state.connector = Some(connector);
        state.connector_checked = true;
        state.bot_name = Some(info.display_name.clone());
        state.stopped_error = None;
        state.last_error = None;
        state.last_error_kind = None;
        Ok(BotInfoView {
            name: info.display_name,
        })
    }

    /// Removes the token and every chat link for this connector.
    #[expect(
        clippy::excessive_nesting,
        reason = "The store guard must drop before the state guard"
    )]
    pub fn clear(&self) -> Result<(), ConnectorRuntimeError> {
        self.vault
            .delete(self.kind.token_reference())
            .map_err(|_| ConnectorRuntimeError::Unavailable)?;
        {
            let store = self.store.lock_or_recover();
            for link in store
                .list_links(self.kind.id())
                .map_err(|_| ConnectorRuntimeError::Unavailable)?
            {
                store
                    .unlink_chat(self.kind.id(), &link.chat_id)
                    .map_err(|_| ConnectorRuntimeError::Unavailable)?;
            }
        }
        let mut state = self.state.lock_or_recover();
        state.cancel.cancel();
        state.cancel = CancellationToken::new();
        expire_pending(&mut state);
        state.connector = None;
        state.connector_checked = false;
        state.bot_name = None;
        state.cursor = None;
        state.pairing_open_until_ms = None;
        state.stopped_error = None;
        state.last_error = None;
        Ok(())
    }

    pub fn status(&self) -> ConnectorStatusView {
        let state = self.state.lock_or_recover();
        let store = self.store.lock_or_recover();
        let linked_chats = store
            .list_links(self.kind.id())
            .unwrap_or_default()
            .into_iter()
            .map(|link| LinkedChatView {
                chat_id: link.chat_id,
                label: link.label,
                paired_at_ms: link.paired_at_ms,
            })
            .collect();
        ConnectorStatusView {
            configured: self.vault.has(self.kind.token_reference()).unwrap_or(false),
            bot_name: state.bot_name.clone(),
            linked_chats,
            pairing_open_until_ms: state
                .pairing_open_until_ms
                .filter(|until| *until > now_ms()),
            last_poll_ms: state.last_poll_ms,
            last_error: state.last_error.clone(),
            last_error_kind: state.last_error_kind.clone(),
        }
    }

    pub fn start_pairing(&self) -> Result<String, ConnectorRuntimeError> {
        let now = now_ms_u64();
        let mut state = self.state.lock_or_recover();
        let Some(code) = state.pairing.new_code(now) else {
            return Err(ConnectorRuntimeError::Unavailable);
        };
        state.pairing_open_until_ms =
            Some(i64::try_from(now.saturating_add(PAIRING_LIFETIME_MS)).unwrap_or(i64::MAX));
        Ok(code)
    }

    pub fn unpair(&self, chat_id: String) -> Result<(), ConnectorRuntimeError> {
        self.store
            .lock_or_recover()
            .unlink_chat(self.kind.id(), &chat_id)
            .map_err(|_| ConnectorRuntimeError::Unavailable)
    }

    pub fn poll_once(&self, wait_ms: i64) -> Result<PollResult, ConnectorRuntimeError> {
        let (connector, cursor, cancel) = self.poll_inputs()?;
        let wait = Duration::from_millis(wait_ms.clamp(0, MAX_POLL_WAIT_MS).cast_unsigned());
        match self.runtime.block_on(connector.poll(cursor, wait, cancel)) {
            Ok(batch) => self.finish_batch(connector, batch),
            Err(error) => self.handle_poll_error(&error),
        }
    }

    pub fn cancel_poll(&self) {
        self.state.lock_or_recover().cancel.cancel();
    }

    pub fn start_polling(&self) {
        let mut state = self.state.lock_or_recover();
        state.cancel = CancellationToken::new();
        state.stopped_error = None;
        state.last_error = None;
        state.last_error_kind = None;
    }

    pub fn send_text(&self, chat_id: String, text: String) -> Result<(), ConnectorRuntimeError> {
        let connector = self.current_connector()?;
        let message = Outbound {
            chat: ChatId(chat_id),
            text: self.redact_and_cut(&text),
            buttons: Vec::new(),
        };
        self.runtime
            .block_on(connector.send(message))
            .map(|_| ())
            .map_err(|error| map_connector_error(&error))
    }
}

#[cfg(test)]
#[path = "connectors_tests.rs"]
mod connectors_tests;
