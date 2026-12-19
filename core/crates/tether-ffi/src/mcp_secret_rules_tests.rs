use super::*;

use crate::mcp_types::{McpEnvEntryInput, McpHeaderInput, McpUrlSecretInput};

#[test]
fn url_placeholder_requires_a_secret_value_on_add() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = super::update_tests::runtime(
        dir.path(),
        std::sync::Arc::new(super::update_tests::PlainPlatform),
        super::update_tests::factory(200),
    );

    assert!(matches!(
        runtime.add_mcp_server(
            "docs",
            "https://example.test/mcp/${TOKEN}",
            Vec::new(),
            Vec::new(),
        ),
        Err(McpRuntimeError::UrlSecretMismatch)
    ));
}

#[test]
fn header_denylist_rejects_every_name_on_add_and_update() {
    let denied = [
        "HoSt",
        "CONTENT-Length",
        "Transfer-Encoding",
        "CONNECTION",
        "Accept",
        "Content-Type",
        "Mcp-Session-Id",
        "MCP-Protocol-Version",
    ];
    let dir = tempfile::tempdir().unwrap();
    let runtime = super::update_tests::runtime(
        dir.path(),
        std::sync::Arc::new(super::update_tests::PlainPlatform),
        super::update_tests::factory(200),
    );
    let id = super::update_tests::add_http(&runtime, "docs");

    for (index, name) in denied.iter().enumerate() {
        assert!(
            matches!(
                runtime.add_mcp_server(
                    &format!("server-{index}"),
                    "https://example.test/mcp",
                    vec![McpHeaderInput {
                        name: (*name).into(),
                        value: "value".into(),
                    }],
                    Vec::new(),
                ),
                Err(McpRuntimeError::HeaderDenied)
            ),
            "{name}"
        );
        let mut input = super::update_tests::update(&id, "docs");
        input.headers = Some(vec![super::McpSecretUpdate {
            name: (*name).into(),
            value: Some("value".into()),
        }]);
        assert!(matches!(
            runtime.update_mcp_server(input),
            Err(McpRuntimeError::HeaderDenied)
        ));
    }
}

#[test]
fn duplicate_secret_names_across_groups_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = super::update_tests::runtime(
        dir.path(),
        std::sync::Arc::new(super::update_tests::PlainPlatform),
        super::update_tests::factory(200),
    );
    let id = super::update_tests::add_http(&runtime, "docs");
    let mut input = super::update_tests::update(&id, "docs");
    input.headers = Some(vec![super::McpSecretUpdate {
        name: "TOKEN".into(),
        value: Some("header".into()),
    }]);
    input.env = Some(vec![super::McpSecretUpdate {
        name: "TOKEN".into(),
        value: Some("env".into()),
    }]);

    assert!(matches!(
        runtime.update_mcp_server(input),
        Err(McpRuntimeError::DuplicateSecretName)
    ));
}

#[test]
fn environment_cap_is_sixteen_on_add_and_update() {
    let entries = (0..17)
        .map(|index| McpEnvEntryInput {
            name: format!("TOKEN_{index}"),
            value: "value".into(),
        })
        .collect::<Vec<_>>();
    let dir = tempfile::tempdir().unwrap();
    let runtime = super::update_tests::runtime(
        dir.path(),
        std::sync::Arc::new(super::update_tests::PlainPlatform),
        super::update_tests::factory(200),
    );

    assert!(matches!(
        runtime.add_stdio_mcp_server("local", "server", Vec::new(), entries.clone()),
        Err(McpRuntimeError::TooManyEnvironmentEntries)
    ));
    let id = runtime
        .add_stdio_mcp_server("local", "server", Vec::new(), Vec::new())
        .unwrap();
    let mut input = super::update_tests::update(&id, "local");
    input.env = Some(
        entries
            .into_iter()
            .map(|entry| super::McpSecretUpdate {
                name: entry.name,
                value: Some(entry.value),
            })
            .collect(),
    );

    assert!(matches!(
        runtime.update_mcp_server(input),
        Err(McpRuntimeError::TooManyEnvironmentEntries)
    ));
}

#[test]
fn header_cap_is_eight() {
    let headers = (0..9)
        .map(|index| McpHeaderInput {
            name: format!("X-Test-{index}"),
            value: "value".into(),
        })
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let runtime = super::update_tests::runtime(
        dir.path(),
        std::sync::Arc::new(super::update_tests::PlainPlatform),
        super::update_tests::factory(200),
    );

    assert!(matches!(
        runtime.add_mcp_server("docs", "https://example.test/mcp", headers, Vec::new()),
        Err(McpRuntimeError::TooManyHeaders)
    ));
}

#[test]
fn every_secret_holding_input_hides_its_value_in_debug() {
    assert_hidden(header_debug());
    assert_hidden(env_debug());
    assert_hidden(url_debug());
    assert_hidden(update_debug());
    assert_hidden(server_update_debug());
}

fn assert_hidden((debug, value): (String, &'static str)) {
    assert!(!debug.contains(value), "{debug}");
}

fn header_debug() -> (String, &'static str) {
    (
        format!(
            "{:?}",
            McpHeaderInput {
                name: "Authorization".into(),
                value: "header-secret".into(),
            }
        ),
        "header-secret",
    )
}

fn env_debug() -> (String, &'static str) {
    (
        format!(
            "{:?}",
            McpEnvEntryInput {
                name: "TOKEN".into(),
                value: "env-secret".into(),
            }
        ),
        "env-secret",
    )
}

fn url_debug() -> (String, &'static str) {
    (
        format!(
            "{:?}",
            McpUrlSecretInput {
                name: "TOKEN".into(),
                value: "url-secret".into(),
            }
        ),
        "url-secret",
    )
}

fn update_debug() -> (String, &'static str) {
    (
        format!(
            "{:?}",
            super::McpSecretUpdate {
                name: "TOKEN".into(),
                value: Some("update-secret".into()),
            }
        ),
        "update-secret",
    )
}

fn server_update_debug() -> (String, &'static str) {
    (
        format!(
            "{:?}",
            super::McpServerUpdateInput {
                id: "id".into(),
                name: "docs".into(),
                url: Some("https://example.test/${TOKEN}".into()),
                command: None,
                args: None,
                headers: Some(vec![super::McpSecretUpdate {
                    name: "TOKEN".into(),
                    value: Some("server-update-secret".into()),
                }]),
                env: None,
                url_secrets: None,
            }
        ),
        "server-update-secret",
    )
}
