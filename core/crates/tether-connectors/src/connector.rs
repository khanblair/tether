//! Contracts and messages shared by chat connectors.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use thiserror::Error;
use tokio_util::sync::CancellationToken;

/// An identifier for a chat owned by a connector.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ChatId(pub String);

/// Information returned after a connector checks its credentials.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectorInfo {
    /// Name shown to the user.
    pub display_name: String,
}

/// A batch of inbound connector events and its next cursor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PollBatch {
    /// Events returned by the connector.
    pub events: Vec<Inbound>,
    /// Cursor to use for the next poll.
    pub cursor: Option<String>,
}

/// An event received from a connector.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Inbound {
    /// A text message from a chat.
    Message {
        /// Source chat.
        chat: ChatId,
        /// Whether the source was a private chat.
        private: bool,
        /// Message text.
        text: String,
    },
    /// A button callback from a chat.
    Action {
        /// Source chat.
        chat: ChatId,
        /// Connector callback identifier.
        action_id: String,
        /// Callback data.
        data: String,
    },
}

/// An outbound text message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outbound {
    /// Destination chat.
    pub chat: ChatId,
    /// Plain text body.
    pub text: String,
    /// Optional buttons.
    pub buttons: Vec<Button>,
}

/// A button attached to an outbound message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Button {
    /// Label shown to the user.
    pub label: String,
    /// Short callback data.
    pub data: String,
}

/// A connector message reference.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageRef {
    /// Chat containing the message.
    pub chat: ChatId,
    /// Connector message identifier.
    pub id: String,
}

/// Errors returned by a connector.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ConnectorError {
    /// Credentials are missing or invalid.
    #[error("invalid connector credentials")]
    InvalidCredentials,
    /// Another poller owns the connector token.
    #[error("connector conflict")]
    Conflict,
    /// The connector asked the caller to wait.
    #[error("connector rate limited for {retry_after_ms} ms")]
    RateLimited {
        /// Milliseconds before the next request may be sent.
        retry_after_ms: u64,
    },
    /// The connector is offline.
    #[error("connector is offline")]
    Offline,
    /// The connector returned an invalid protocol response.
    #[error("connector protocol error: {0}")]
    Protocol(String),
    /// The operation was cancelled.
    #[error("connector operation cancelled")]
    Cancelled,
}

/// A boxed connector future.
pub type ConnectorFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The common identity and credential check for a connector.
pub trait Connector: Send + Sync {
    /// Returns the stable connector identifier.
    fn id(&self) -> &str;

    /// Checks the configured credentials.
    fn check(
        &self,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<ConnectorInfo, ConnectorError>>;
}

/// A connector that can receive and send chat messages.
pub trait ChatConnector: Connector {
    /// Polls for messages after an optional cursor.
    fn poll(
        &self,
        cursor: Option<String>,
        wait: Duration,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<PollBatch, ConnectorError>>;

    /// Sends a message.
    fn send(&self, message: Outbound) -> ConnectorFuture<'_, Result<MessageRef, ConnectorError>>;

    /// Edits a sent message.
    fn edit(
        &self,
        target: &MessageRef,
        text: &str,
    ) -> ConnectorFuture<'_, Result<(), ConnectorError>>;

    /// Acknowledges a connector callback.
    fn ack(&self, action_id: &str) -> ConnectorFuture<'_, Result<(), ConnectorError>>;
}

#[cfg(test)]
/// Test-only connector implementations.
pub mod testing {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;

    /// A scripted chat connector used by contract tests.
    pub struct FakeChat {
        id: String,
        batches: Mutex<VecDeque<PollBatch>>,
        sends: Mutex<Vec<Outbound>>,
    }

    impl FakeChat {
        /// Creates an empty fake connector.
        #[must_use]
        pub fn new(id: &str) -> Self {
            Self {
                id: id.to_owned(),
                batches: Mutex::new(VecDeque::new()),
                sends: Mutex::new(Vec::new()),
            }
        }

        /// Adds a batch returned by the next poll.
        pub fn push_batch(&self, batch: PollBatch) {
            self.batches
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_back(batch);
        }

        /// Returns sent messages in send order.
        pub fn sends(&self) -> Vec<Outbound> {
            self.sends
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }

        fn record_send(&self, message: &Outbound) -> String {
            let mut sends = self
                .sends
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            sends.push(message.clone());
            sends.len().to_string()
        }
    }

    impl Connector for FakeChat {
        fn id(&self) -> &str {
            &self.id
        }

        fn check(
            &self,
            cancel: CancellationToken,
        ) -> ConnectorFuture<'_, Result<ConnectorInfo, ConnectorError>> {
            Box::pin(std::future::ready(check_result(&cancel)))
        }
    }

    impl ChatConnector for FakeChat {
        fn poll(
            &self,
            _cursor: Option<String>,
            _wait: Duration,
            cancel: CancellationToken,
        ) -> ConnectorFuture<'_, Result<PollBatch, ConnectorError>> {
            let batch = self
                .batches
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .pop_front();
            Box::pin(std::future::ready(poll_result(&cancel, batch)))
        }

        fn send(
            &self,
            message: Outbound,
        ) -> ConnectorFuture<'_, Result<MessageRef, ConnectorError>> {
            let id = self.record_send(&message);
            Box::pin(std::future::ready(Ok(MessageRef {
                chat: message.chat,
                id,
            })))
        }

        fn edit(
            &self,
            _target: &MessageRef,
            _text: &str,
        ) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
            Box::pin(std::future::ready(Ok(())))
        }

        fn ack(&self, _action_id: &str) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
            Box::pin(std::future::ready(Ok(())))
        }
    }

    fn check_result(cancel: &CancellationToken) -> Result<ConnectorInfo, ConnectorError> {
        if cancel.is_cancelled() {
            Err(ConnectorError::Cancelled)
        } else {
            Ok(ConnectorInfo {
                display_name: "Fake chat".into(),
            })
        }
    }

    fn poll_result(
        cancel: &CancellationToken,
        batch: Option<PollBatch>,
    ) -> Result<PollBatch, ConnectorError> {
        if cancel.is_cancelled() {
            Err(ConnectorError::Cancelled)
        } else {
            Ok(batch.unwrap_or(PollBatch {
                events: Vec::new(),
                cursor: None,
            }))
        }
    }
}
