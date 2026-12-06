//! Network connectors used by the Tether core.

mod backend;
mod connector;
mod content;
mod fetch;
mod html;
mod ip;
mod pairing;
mod random;
mod router;

pub use backend::{ReqwestWebBackend, WebBackend, WebBody, WebFuture, WebReply};
#[cfg(test)]
pub use connector::testing;
pub use connector::{
    Button, ChatConnector, ChatId, Connector, ConnectorError, ConnectorFuture, ConnectorInfo,
    Inbound, MessageRef, Outbound, PollBatch,
};
pub use fetch::{FetchError, FetchOptions, FetchedPage, WebFetcher};
pub use ip::is_public_ip;
pub use pairing::{PairOutcome, Pairing};
pub use router::{
    APPROVAL_TOKEN_LENGTH, HELP_TEXT, LinkedChats, PendingApprovalInfo, RouteAction, Router,
};

#[cfg(test)]
mod hardening_tests;

#[cfg(test)]
mod connector_tests;
#[cfg(test)]
mod pairing_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod router_tests;
