use std::sync::{Arc, Mutex};

use tether_secrets::Secret;

use super::credential::OAuthCredential;
use super::discovery::Discovery;
use super::http::{OAuthFuture, OAuthHttp, OAuthHttpError, OAuthRequest, OAuthResponse};
use super::registration::{RegistrationError, register};
use super::token::{TokenError, exchange_code, refresh};

struct MockHttp {
    responses: Mutex<Vec<Result<OAuthResponse, OAuthHttpError>>>,
    requests: Mutex<Vec<OAuthRequest>>,
}

impl MockHttp {
    fn new(responses: Vec<Result<OAuthResponse, OAuthHttpError>>) -> Self {
        Self {
            responses: Mutex::new(responses),
            requests: Mutex::new(Vec::new()),
        }
    }
}

impl OAuthHttp for MockHttp {
    fn send(&self, request: OAuthRequest) -> OAuthFuture {
        self.requests.lock().unwrap().push(request);
        let response = self.responses.lock().unwrap().remove(0);
        Box::pin(async move { response })
    }
}

#[tokio::test]
async fn registration_posts_the_rfc7591_shape_and_accepts_200_or_201() {
    for status in [200, 201] {
        let http = Arc::new(MockHttp::new(vec![json_response(
            status,
            r#"{"client_id":"fake-client","client_secret":"fake-secret"}"#,
        )]));
        let client = register(
            &*http,
            &discovery_with_registration(),
            "http://127.0.0.1:4000/callback",
        )
        .await
        .unwrap();
        assert_eq!(client.client_id, "fake-client");
        let body = http.requests.lock().unwrap().remove(0).json.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["client_name"], "Tether");
        assert_eq!(value["application_type"], "native");
        assert_eq!(value["token_endpoint_auth_method"], "none");
        assert_eq!(value["grant_types"][0], "authorization_code");
        assert_eq!(value["grant_types"][1], "refresh_token");
        assert_eq!(value["response_types"][0], "code");
    }
}

#[tokio::test]
async fn registration_rejects_bad_status_and_oversize_id() {
    let http = Arc::new(MockHttp::new(vec![json_response(400, "{}")]));
    assert_eq!(
        register(
            &*http,
            &discovery_with_registration(),
            "http://127.0.0.1:4000/callback"
        )
        .await
        .unwrap_err(),
        RegistrationError::Rejected
    );
    let long_id = "x".repeat(513);
    let body = format!(r#"{{"client_id":"{long_id}"}}"#);
    let http = Arc::new(MockHttp::new(vec![json_response(201, &body)]));
    assert_eq!(
        register(
            &*http,
            &discovery_with_registration(),
            "http://127.0.0.1:4000/callback"
        )
        .await
        .unwrap_err(),
        RegistrationError::Invalid
    );
}

#[tokio::test]
async fn code_exchange_posts_all_required_fields() {
    let http = Arc::new(MockHttp::new(vec![json_response(
        200,
        r#"{"access_token":"fake-access","token_type":"Bearer","expires_in":12,"refresh_token":"fake-refresh","scope":"read"}"#,
    )]));
    let tokens = exchange_code(
        &*http,
        &discovery_with_registration(),
        "fake-client",
        Some(&Secret::from_text("fake-secret")),
        "fake-code",
        "http://127.0.0.1:4000/callback",
        "fake-verifier",
    )
    .await
    .unwrap();
    assert_eq!(tokens.expires_in, 12);
    let request = http.requests.lock().unwrap().remove(0);
    assert_eq!(
        request
            .form
            .iter()
            .find(|(name, _)| name == "code")
            .unwrap()
            .1,
        "fake-code"
    );
    assert_eq!(
        request
            .form
            .iter()
            .find(|(name, _)| name == "resource")
            .unwrap()
            .1,
        "https://server.invalid/mcp"
    );
    assert!(
        request
            .form
            .iter()
            .any(|(name, value)| name == "client_secret" && value == "fake-secret")
    );
}

#[tokio::test]
async fn token_response_bounds_errors_and_defaults_expiry() {
    let cases = [
        (
            r#"{"access_token":"fake-access","token_type":"bearer"}"#,
            3600,
        ),
        (
            r#"{"access_token":"fake-access","token_type":"bearer","expires_in":99999999}"#,
            30 * 24 * 60 * 60,
        ),
    ];
    for (body, expiry) in cases {
        let http = Arc::new(MockHttp::new(vec![json_response(200, body)]));
        let tokens = exchange_code(
            &*http,
            &discovery_with_registration(),
            "fake-client",
            None,
            "fake-code",
            "http://127.0.0.1/callback",
            "fake-verifier",
        )
        .await
        .unwrap();
        assert_eq!(tokens.expires_in, expiry);
    }
    for body in [
        r#"{"access_token":"fake-access","token_type":"basic"}"#,
        r#"{"access_token":"fake-access","token_type":"bearer","expires_in":-1}"#,
    ] {
        let http = Arc::new(MockHttp::new(vec![json_response(200, body)]));
        assert_eq!(
            exchange_code(
                &*http,
                &discovery_with_registration(),
                "fake-client",
                None,
                "fake-code",
                "http://127.0.0.1/callback",
                "fake-verifier"
            )
            .await
            .unwrap_err(),
            TokenError::Rejected
        );
    }
}

#[tokio::test]
async fn invalid_grant_and_transient_failures_are_safe() {
    let http = Arc::new(MockHttp::new(vec![json_response(
        400,
        r#"{"error":"invalid_grant","error_description":"do not show"}"#,
    )]));
    assert_eq!(
        exchange_code(
            &*http,
            &discovery_with_registration(),
            "fake-client",
            None,
            "fake-code",
            "http://127.0.0.1/callback",
            "fake-verifier"
        )
        .await
        .unwrap_err(),
        TokenError::InvalidGrant
    );
    let http = Arc::new(MockHttp::new(vec![Ok(OAuthResponse {
        status: 503,
        headers: Vec::new(),
        body: Vec::new(),
    })]));
    assert_eq!(
        exchange_code(
            &*http,
            &discovery_with_registration(),
            "fake-client",
            None,
            "fake-code",
            "http://127.0.0.1/callback",
            "fake-verifier"
        )
        .await
        .unwrap_err(),
        TokenError::Transient
    );
}

#[tokio::test]
async fn refresh_uses_the_stored_fields_and_accepts_a_missing_new_refresh_token() {
    let http = Arc::new(MockHttp::new(vec![json_response(
        200,
        r#"{"access_token":"fake-new-access","token_type":"bearer","expires_in":600}"#,
    )]));
    let tokens = refresh(&*http, &credential()).await.unwrap();
    assert!(tokens.refresh_token.is_none());
    let request = http.requests.lock().unwrap().remove(0);
    assert!(
        request
            .form
            .iter()
            .any(|(name, value)| name == "grant_type" && value == "refresh_token")
    );
    assert!(
        request
            .form
            .iter()
            .any(|(name, value)| name == "refresh_token" && value == "fake-refresh")
    );
}

fn discovery_with_registration() -> Discovery {
    Discovery {
        resource: "https://server.invalid/mcp".into(),
        issuer: "https://issuer.invalid".into(),
        authorization_endpoint: "https://issuer.invalid/a".into(),
        token_endpoint: "https://issuer.invalid/token".into(),
        registration_endpoint: Some("https://issuer.invalid/register".into()),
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
        client_secret: None,
        access_token: Secret::from_text("fake-access"),
        refresh_token: Some(Secret::from_text("fake-refresh")),
        expires_at_ms: 1000,
        scope: None,
        resource: "https://server.invalid/mcp".into(),
    }
}

#[allow(clippy::unnecessary_wraps)]
fn json_response(status: u16, body: &str) -> Result<OAuthResponse, OAuthHttpError> {
    Ok(OAuthResponse {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    })
}
