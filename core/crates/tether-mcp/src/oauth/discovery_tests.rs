use std::sync::{Arc, Mutex};

use super::challenge::BearerChallenge;
use super::discovery::{DiscoveryError, discover};
use super::http::{OAuthFuture, OAuthHttp, OAuthHttpError, OAuthRequest, OAuthResponse};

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

    fn urls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.url.clone())
            .collect()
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
async fn challenge_metadata_url_is_used_first() {
    let http = Arc::new(MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid/mcp","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(200, &login_json("https://issuer.invalid")),
    ]));
    let challenge = BearerChallenge {
        resource_metadata: Some("https://metadata.invalid/protected".into()),
        scope: None,
        error: None,
    };
    let result = discover(
        http.as_ref(),
        "https://server.invalid/mcp?fake=query",
        Some(&challenge),
    )
    .await
    .unwrap();
    assert_eq!(result.resource, "https://server.invalid/mcp");
    assert_eq!(http.urls()[0], "https://metadata.invalid/protected");
}

#[tokio::test]
async fn protected_metadata_fallbacks_keep_the_path_order() {
    let http = Arc::new(MockHttp::new(vec![
        json_response(404, "{}"),
        json_response(
            200,
            r#"{"resource":"https://server.invalid/mcp","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(404, "{}"),
        json_response(200, &login_json("https://issuer.invalid")),
    ]));
    discover(http.as_ref(), "https://server.invalid/mcp", None)
        .await
        .unwrap();
    assert_eq!(
        http.urls(),
        vec![
            "https://server.invalid/.well-known/oauth-protected-resource/mcp",
            "https://server.invalid/.well-known/oauth-protected-resource",
            "https://issuer.invalid/.well-known/oauth-authorization-server",
            "https://issuer.invalid/.well-known/openid-configuration",
        ]
    );
}

#[tokio::test]
async fn path_issuer_fallback_order_is_exact() {
    let http = Arc::new(MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid","authorization_servers":["https://issuer.invalid/t1"]}"#,
        ),
        json_response(404, "{}"),
        json_response(404, "{}"),
        json_response(200, &login_json("https://issuer.invalid/t1")),
    ]));
    discover(http.as_ref(), "https://server.invalid", None)
        .await
        .unwrap();
    assert_eq!(
        &http.urls()[1..],
        [
            "https://issuer.invalid/.well-known/oauth-authorization-server/t1",
            "https://issuer.invalid/.well-known/openid-configuration/t1",
            "https://issuer.invalid/t1/.well-known/openid-configuration",
        ]
    );
}

#[tokio::test]
async fn discovery_rejects_unsafe_or_mismatched_metadata() {
    let http = Arc::new(MockHttp::new(vec![json_response(
        200,
        r#"{"resource":"https://other.invalid","authorization_servers":[]}"#,
    )]));
    assert_eq!(
        discover(http.as_ref(), "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::Invalid
    );

    let http = Arc::new(MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(
            200,
            r#"{"issuer":"https://other.invalid","authorization_endpoint":"http://issuer.invalid/a","token_endpoint":"https://issuer.invalid/t","code_challenge_methods_supported":["S256"]}"#,
        ),
        json_response(404, "{}"),
        json_response(404, "{}"),
    ]));
    assert_eq!(
        discover(http.as_ref(), "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::Invalid
    );
}

#[tokio::test]
async fn discovery_requires_pkce_and_caps_requests() {
    let http = Arc::new(MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(
            200,
            r#"{"issuer":"https://issuer.invalid","authorization_endpoint":"https://issuer.invalid/a","token_endpoint":"https://issuer.invalid/t"}"#,
        ),
    ]));
    assert_eq!(
        discover(http.as_ref(), "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::PkceUnsupported
    );

    let issuers = (0..4)
        .map(|index| format!("https://issuer{index}.invalid"))
        .collect::<Vec<_>>();
    let body = format!(
        r#"{{"resource":"https://server.invalid","authorization_servers":{}}}"#,
        serde_json::to_string(&issuers).unwrap()
    );
    let responses = std::iter::once(json_response(200, &body))
        .chain((0..10).map(|_| json_response(404, "{}")))
        .collect();
    let http = Arc::new(MockHttp::new(responses));
    assert_eq!(
        discover(http.as_ref(), "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::RequestLimit
    );
    assert_eq!(http.urls().len(), 8);
}

#[tokio::test]
async fn a_different_issuer_in_valid_metadata_is_refused() {
    // The endpoints and PKCE are fine. Only the issuer differs from the one that was asked for.
    let http = MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(200, &login_json("https://other.invalid")),
        json_response(200, &login_json("https://other.invalid")),
    ]);
    assert_eq!(
        discover(&http, "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::Invalid
    );
}

#[tokio::test]
async fn a_login_service_that_lists_only_other_pkce_methods_is_refused() {
    let http = MockHttp::new(vec![
        json_response(
            200,
            r#"{"resource":"https://server.invalid","authorization_servers":["https://issuer.invalid"]}"#,
        ),
        json_response(
            200,
            r#"{"issuer":"https://issuer.invalid","authorization_endpoint":"https://issuer.invalid/a","token_endpoint":"https://issuer.invalid/t","code_challenge_methods_supported":["plain"]}"#,
        ),
    ]);
    assert_eq!(
        discover(&http, "https://server.invalid", None)
            .await
            .unwrap_err(),
        DiscoveryError::PkceUnsupported
    );
}

fn login_json(issuer: &str) -> String {
    format!(
        r#"{{"issuer":"{issuer}","authorization_endpoint":"{issuer}/authorize","token_endpoint":"{issuer}/token","code_challenge_methods_supported":["S256"],"authorization_response_iss_parameter_supported":true}}"#
    )
}

#[allow(clippy::unnecessary_wraps)]
fn json_response(status: u16, body: &str) -> Result<OAuthResponse, OAuthHttpError> {
    Ok(OAuthResponse {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    })
}
