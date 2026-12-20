use super::super::error::http_error;
use super::super::{McpError, McpServerConfig, Secret};
use super::challenge::parse_bearer_challenge;

#[test]
fn parses_quoted_unquoted_mixed_case_and_commas() {
    let value = r#"Basic realm="other", bEaReR resource_metadata="https://login.invalid/meta?a=1,b=2", scope=read, error="insufficient_scope""#;
    let challenge = parse_bearer_challenge(value).unwrap();
    assert_eq!(
        challenge.unwrap().resource_metadata.as_deref(),
        Some("https://login.invalid/meta?a=1,b=2")
    );
    let challenge = parse_bearer_challenge("Bearer scope=read write").unwrap();
    assert_eq!(challenge.unwrap().scope.as_deref(), Some("read"));
}

#[test]
fn picks_bearer_from_several_challenges() {
    let challenge =
        parse_bearer_challenge("Basic realm=one, Digest realm=two, Bearer scope=files").unwrap();
    assert_eq!(challenge.unwrap().scope.as_deref(), Some("files"));
}

#[test]
fn no_bearer_challenge_returns_none() {
    assert_eq!(
        parse_bearer_challenge("Basic realm=one, Digest realm=two").unwrap(),
        None
    );
}

#[test]
fn oversize_header_is_rejected() {
    let value = "x".repeat(8 * 1024 + 1);
    assert!(parse_bearer_challenge(&value).is_err());
}

#[test]
fn auth_required_keeps_safe_display_and_needs_no_saved_secret() {
    let error = http_error(
        "demo",
        401,
        &[("WWW-Authenticate".into(), "Bearer scope=read".into())],
        Some(&config(Vec::new(), Vec::new())),
    );
    assert!(matches!(error, McpError::AuthRequired { status: 401, .. }));
    assert!(format!("{error}").contains("HTTP status 401"));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "This covers the complete AuthRequired decision table."
)]
fn auth_required_only_applies_to_the_expected_status_and_config() {
    let challenge = vec![(
        "WWW-Authenticate".into(),
        "Bearer error=insufficient_scope".into(),
    )];
    assert!(matches!(
        http_error(
            "demo",
            403,
            &challenge,
            Some(&config(Vec::new(), Vec::new()))
        ),
        McpError::AuthRequired { .. }
    ));
    for status in [401, 403] {
        assert_eq!(
            matches!(
                http_error(
                    "demo",
                    status,
                    &[("WWW-Authenticate".into(), "Bearer".into())],
                    Some(&config(Vec::new(), Vec::new()))
                ),
                McpError::AuthRequired { .. }
            ),
            status == 401
        );
    }
    assert!(matches!(
        http_error(
            "demo",
            403,
            &[("WWW-Authenticate".into(), "Bearer".into())],
            Some(&config(Vec::new(), Vec::new()))
        ),
        McpError::Http { .. }
    ));
    assert!(matches!(
        http_error("demo", 401, &[], Some(&config(Vec::new(), Vec::new()))),
        McpError::Http { .. }
    ));
    assert!(matches!(
        http_error(
            "demo",
            401,
            &challenge,
            Some(&config(
                vec![("x-key".into(), Secret::from_text("fake-key"))],
                Vec::new()
            ))
        ),
        McpError::Http { .. }
    ));
    assert!(matches!(
        http_error(
            "demo",
            401,
            &challenge,
            Some(&config(
                Vec::new(),
                vec![("KEY".into(), Secret::from_text("fake-key"))]
            ))
        ),
        McpError::Http { .. }
    ));
}

fn config(headers: Vec<(String, Secret)>, url_secrets: Vec<(String, Secret)>) -> McpServerConfig {
    McpServerConfig {
        name: "demo".into(),
        url: "https://demo.invalid/mcp".into(),
        headers,
        url_secrets,
    }
}
