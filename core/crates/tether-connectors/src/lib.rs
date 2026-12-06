//! Network connectors used by the Tether core.

mod backend;
mod connector;
mod content;
mod discord;
mod fetch;
mod google;
mod html;
mod ip;
mod pairing;
mod random;
mod router;
mod telegram;

pub use backend::{ReqwestWebBackend, WebBackend, WebBody, WebFuture, WebReply};
#[cfg(test)]
pub use connector::testing;
pub use connector::{
    Button, ChatConnector, ChatId, Connector, ConnectorError, ConnectorFuture, ConnectorInfo,
    Inbound, MessageRef, Outbound, PollBatch,
};
pub use discord::{
    DiscordConnector, DiscordHttp, DiscordHttpError, DiscordHttpFuture, DiscordReply,
};
pub use fetch::{FetchError, FetchOptions, FetchedPage, WebFetcher};
pub use google::{
    DeviceCode, DriveFile, DriveKind, DriveWriteResult, GoogleClient, GoogleError, GoogleFuture,
    GoogleHttp, GoogleRequest, GoogleResponse, ReqwestGoogleHttp, SheetsReadResult, SignIn,
    valid_file_id, valid_range, validate_google_url,
};
pub use ip::is_public_ip;
pub use pairing::{PairOutcome, Pairing};
pub use router::{
    APPROVAL_TOKEN_LENGTH, HELP_TEXT, LinkedChats, PendingApprovalInfo, RouteAction, Router,
};
pub use telegram::{
    TelegramConnector, TelegramHttp, TelegramHttpError, TelegramHttpFuture, TelegramReply,
};

#[cfg(test)]
mod hardening_tests;

#[cfg(test)]
mod google_flow_tests;
#[cfg(test)]
mod google_tests;

#[cfg(test)]
mod connector_tests;
#[cfg(test)]
mod discord_gateway_tests;
#[cfg(test)]
mod discord_tests;
#[cfg(test)]
mod pairing_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod router_tests;
#[cfg(test)]
mod telegram_tests;
