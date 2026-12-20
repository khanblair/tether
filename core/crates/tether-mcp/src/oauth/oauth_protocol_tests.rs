use reqwest::Url;
use tether_secrets::Secret;

use super::authorize::{
    AuthorizeError, build_authorization_url, has_exact_state, validate_redirect,
};
use super::credential::OAuthCredential;
use super::discovery::Discovery;
use super::pkce::Pkce;

#[test]
fn authorization_url_contains_encoded_oauth_parameters() {
    let discovery = discovery();
    let pkce = Pkce::generate().unwrap();
    let url = build_authorization_url(
        &discovery,
        "client id",
        "http://127.0.0.1:4321/callback",
        &pkce,
        "state value",
        Some("read write"),
    )
    .unwrap();
    let parsed = Url::parse(&url).unwrap();
    let params: Vec<_> = parsed.query_pairs().collect();
    assert!(params.contains(&("response_type".into(), "code".into())));
    assert!(params.contains(&("client_id".into(), "client id".into())));
    assert!(params.contains(&(
        "redirect_uri".into(),
        "http://127.0.0.1:4321/callback".into()
    )));
    assert!(params.contains(&("code_challenge_method".into(), "S256".into())));
    assert!(params.contains(&("state".into(), "state value".into())));
    assert!(params.contains(&("resource".into(), "https://server.invalid/mcp".into())));
    assert!(params.contains(&("scope".into(), "read write".into())));
    assert!(url.contains("client+id"));
    assert!(!url.contains("?key="));
}

#[test]
fn exact_state_accepts_only_one_matching_value() {
    assert!(has_exact_state("code=a&state=fake-state", "fake-state"));
    assert!(has_exact_state("?state=fake-state", "fake-state"));
    assert!(!has_exact_state("code=a&state=other", "fake-state"));
    assert!(!has_exact_state("code=a", "fake-state"));
    assert!(!has_exact_state(
        "state=fake-state&state=fake-state",
        "fake-state"
    ));
    assert!(!has_exact_state(
        "state=fake-state&state=other",
        "fake-state"
    ));
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "This covers each redirect validation rule in one table."
)]
fn redirect_validation_checks_state_issuer_and_duplicates() {
    assert_eq!(
        validate_redirect(
            "code=fake-code&state=fake-state",
            "fake-state",
            "https://issuer.invalid",
            false
        )
        .unwrap(),
        "fake-code"
    );
    assert!(matches!(
        validate_redirect(
            "code=fake-code&state=wrong",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::StateMismatch)
    ));
    assert!(matches!(
        validate_redirect(
            "code=fake-code&state=fake-state&iss=https%3A%2F%2Fother.invalid",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::IssuerMismatch)
    ));
    assert!(matches!(
        validate_redirect(
            "code=fake-code&state=fake-state",
            "fake-state",
            "https://issuer.invalid",
            true
        ),
        Err(AuthorizeError::MissingIssuer)
    ));
    assert!(matches!(
        validate_redirect(
            "code=fake-code&code=other&state=fake-state",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::DuplicateParameter)
    ));
    assert!(matches!(
        validate_redirect(
            "state=fake-state&state=other",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::DuplicateParameter)
    ));
    assert!(matches!(
        validate_redirect(
            "error=access_denied&state=fake-state",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::Denied)
    ));
    assert!(matches!(
        validate_redirect(
            "state=fake-state",
            "fake-state",
            "https://issuer.invalid",
            false
        ),
        Err(AuthorizeError::MissingCode)
    ));
}

#[test]
fn redirect_errors_never_debug_or_display_the_code() {
    let error = validate_redirect(
        "code=fake-code&state=wrong",
        "fake-state",
        "https://issuer.invalid",
        false,
    )
    .unwrap_err();
    assert!(!format!("{error:?}").contains("fake-code"));
    assert!(!format!("{error}").contains("fake-code"));
}

#[test]
fn credential_round_trips_and_hides_tokens() {
    let credential = credential();
    let bytes = credential.to_bytes().unwrap();
    let restored = OAuthCredential::from_bytes(&bytes).unwrap();
    assert_eq!(restored.issuer, credential.issuer);
    assert_eq!(restored.expires_at_ms, credential.expires_at_ms);
    assert_eq!(restored.access_token.expose_text().unwrap(), "fake-access");
    assert!(format!("{credential:?}").contains("access_token"));
    assert!(!format!("{credential:?}").contains("fake-access"));
    assert!(credential.needs_refresh(1_000_000 - 60_000));
    assert!(!credential.needs_refresh(1_000_000 - 60_001));
}

#[test]
fn credential_bounds_are_enforced() {
    let mut bytes = credential().to_bytes().unwrap();
    let index = bytes
        .windows(b"fake-access".len())
        .enumerate()
        .find_map(|(index, value)| (value == b"fake-access").then_some(index))
        .unwrap();
    bytes.splice(
        index..index + b"fake-access".len(),
        "x".repeat(8 * 1024 + 1).bytes(),
    );
    assert!(OAuthCredential::from_bytes(&bytes).is_err());
}

fn discovery() -> Discovery {
    Discovery {
        resource: "https://server.invalid/mcp".into(),
        issuer: "https://issuer.invalid".into(),
        authorization_endpoint: "https://issuer.invalid/authorize".into(),
        token_endpoint: "https://issuer.invalid/token".into(),
        registration_endpoint: None,
        revocation_endpoint: None,
        scopes: None,
        iss_parameter_supported: false,
    }
}

fn credential() -> OAuthCredential {
    OAuthCredential {
        issuer: "https://issuer.invalid".into(),
        token_endpoint: "https://issuer.invalid/token".into(),
        revocation_endpoint: None,
        client_id: "fake-client".into(),
        client_secret: Some(Secret::from_text("fake-client-secret")),
        access_token: Secret::from_text("fake-access"),
        refresh_token: Some(Secret::from_text("fake-refresh")),
        expires_at_ms: 1_000_000,
        scope: Some("read".into()),
        resource: "https://server.invalid/mcp".into(),
    }
}
