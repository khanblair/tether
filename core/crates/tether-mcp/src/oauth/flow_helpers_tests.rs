use super::authorize::AuthorizeError;
use super::flow::OAuthError;
use super::flow_helpers::map_authorize;

#[test]
fn authorization_denial_is_distinct_from_invalid_redirects() {
    assert_eq!(map_authorize(AuthorizeError::Denied), OAuthError::Denied);

    for error in [
        AuthorizeError::StateMismatch,
        AuthorizeError::IssuerMismatch,
        AuthorizeError::MissingIssuer,
        AuthorizeError::MissingCode,
        AuthorizeError::DuplicateParameter,
        AuthorizeError::InvalidQuery,
        AuthorizeError::InvalidEndpoint,
    ] {
        assert_eq!(map_authorize(error), OAuthError::Invalid);
    }
}
