//! Unit tests for MCP input validation and status text.

use super::*;
use tether_engine::McpServerStatus;

#[test]
fn add_validation_accepts_the_documented_boundary_values() {
    assert!(validate_name("a").is_ok());
    assert!(validate_name(&"a".repeat(40)).is_ok());
    assert!(
        validate_headers(&[McpHeaderInput {
            name: "X-Test-1".into(),
            value: "x".repeat(MAX_HEADER_VALUE_BYTES),
        }])
        .is_ok()
    );
    assert!(validate_url("https://example.test/mcp").is_ok());
}

#[test]
fn add_validation_rejects_each_invalid_rule() {
    assert!(validate_name("A").is_err());
    assert!(validate_name("-server").is_err());
    assert!(validate_name(&"a".repeat(41)).is_err());
    assert!(validate_url("http://example.test/mcp").is_err());
    assert!(validate_url("https://user@example.test/mcp").is_err());
    assert!(
        validate_headers(&[McpHeaderInput {
            name: "bad_name".into(),
            value: "x".into(),
        }])
        .is_err()
    );
    assert!(
        validate_headers(&[McpHeaderInput {
            name: "X-Test".into(),
            value: "x".repeat(MAX_HEADER_VALUE_BYTES + 1),
        }])
        .is_err()
    );
    assert!(
        validate_headers(
            &(0..=MAX_HEADERS)
                .map(|index| McpHeaderInput {
                    name: format!("X-{index}"),
                    value: "v".into(),
                })
                .collect::<Vec<_>>()
        )
        .is_err()
    );
}

#[test]
fn status_text_does_not_include_failure_details() {
    assert_eq!(
        status_text(&McpServerStatus::Failed("header-secret".into())),
        "failed"
    );
}
