mod authorize;
mod challenge;
mod credential;
mod discovery;
mod flow;
mod flow_helpers;
mod http;
mod listener;
mod pkce;
mod registration;
mod token;
mod transport;

pub use challenge::BearerChallenge;
pub use credential::{CredentialError, CredentialStore, OAuthCredential, origin_for_url};
pub use flow::{Begin, OAuthError, OAuthFlow, PastedClient, PendingSignIn, SignInRequest};
pub use http::{
    OAuthFuture, OAuthHttp, OAuthHttpError, OAuthMethod, OAuthRequest, OAuthResponse,
    ReqwestOAuthHttp,
};
pub use transport::{BearerFuture, BearerProvider, OAuthTransport, StoredBearer};

pub(crate) use challenge::parse_bearer_challenge;

#[cfg(test)]
#[path = "challenge_tests.rs"]
mod challenge_tests;

#[cfg(test)]
#[path = "pkce_tests.rs"]
mod pkce_tests;

#[cfg(test)]
#[path = "oauth_protocol_tests.rs"]
mod oauth_protocol_tests;

#[cfg(test)]
#[path = "discovery_tests.rs"]
mod discovery_tests;

#[cfg(test)]
#[path = "token_registration_tests.rs"]
mod token_registration_tests;

#[cfg(test)]
#[path = "transport_tests.rs"]
mod transport_tests;

#[cfg(test)]
#[path = "transport_oauth_tests.rs"]
mod transport_oauth_tests;

#[cfg(test)]
#[path = "flow_helpers_tests.rs"]
mod flow_helpers_tests;
