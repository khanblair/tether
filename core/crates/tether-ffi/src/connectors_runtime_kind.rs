use std::sync::Arc;

use tether_connectors::{ChatConnector, ConnectorError, DiscordConnector, TelegramConnector};

pub(super) type ConnectorFactory =
    Arc<dyn Fn(&str) -> Result<Arc<dyn ChatConnector>, ConnectorError> + Send + Sync>;

#[derive(Clone, Copy)]
pub(super) enum ConnectorKind {
    Telegram,
    Discord,
}

impl ConnectorKind {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Telegram => "telegram",
            Self::Discord => "discord",
        }
    }

    pub(super) fn token_reference(self) -> &'static str {
        match self {
            Self::Telegram => "connector-telegram-token",
            Self::Discord => "connector-discord-token",
        }
    }

    pub(super) fn factory(self) -> ConnectorFactory {
        Arc::new(move |token| match self {
            Self::Telegram => TelegramConnector::new(token)
                .map(|connector| Arc::new(connector) as Arc<dyn ChatConnector>),
            Self::Discord => DiscordConnector::new(token)
                .map(|connector| Arc::new(connector) as Arc<dyn ChatConnector>),
        })
    }
}
