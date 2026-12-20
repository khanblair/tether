use super::{MAX_IMPORT_BYTES, ParsedServer, parse_mcp_config};
use crate::mcp_types::McpRuntimeError;

fn parse(text: &str) -> ParsedServer {
    parse_mcp_config(text, &[]).unwrap().servers.remove(0)
}

#[test]
fn parses_claude_http_header_prefix_without_exposing_value() {
    let server = parse(
        r#"{"mcpServers":{"Docs":{"url":"https://example.test/mcp","headers":{"Authorization":"Bearer ${API_KEY}"}}}}"#,
    );

    assert_eq!(server.transport, "http");
    assert_eq!(server.headers[0].name, "Authorization");
    assert_eq!(server.headers[0].prefix, "Bearer ");
    assert_eq!(server.headers[0].variable.as_deref(), Some("API_KEY"));
    assert!(!server.address.contains("API_KEY"));
}

#[test]
fn parses_vscode_input_placeholder() {
    let server =
        parse(r#"{"servers":{"docs":{"type":"http","url":"https://example.test/${input:key}"}}}"#);

    assert_eq!(server.url_secrets[0].name, "key");
    assert_eq!(server.url, "https://example.test/${key}");
}

#[test]
fn parses_stdio_environment_placeholder_and_literal() {
    let server = parse(
        r#"{"mcpServers":{"local":{"command":"node","env":{"EXA_API_KEY":"${EXA_API_KEY}","MODE":"prod"}}}}"#,
    );

    assert_eq!(server.transport, "stdio");
    assert_eq!(server.env[0].variable.as_deref(), Some("EXA_API_KEY"));
    assert_eq!(server.env[1].value.as_deref(), Some("prod"));
}

#[test]
fn parses_url_placeholder_and_stores_literal_query_key() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?api_key=literal-key&mode=fast&token=${KEY}"}}}"#,
    );

    assert!(server.url.contains("api_key=${API_KEY}"));
    assert!(server.address.contains("api_key=${API_KEY}"));
    assert!(server.url.contains("token=${KEY}"));
    let api_key = server
        .url_secrets
        .iter()
        .find(|slot| slot.name == "API_KEY")
        .unwrap();
    assert_eq!(api_key.variable, None);
    assert_eq!(api_key.prefix, "");
    assert_eq!(api_key.value.as_deref(), Some("literal-key"));
    assert!(
        server
            .notes
            .iter()
            .any(|note| note == "key in the URL was saved as a secret")
    );
    assert!(!server.notes.iter().any(|note| note == "key in the URL"));
    assert!(!server.url.contains("literal-key"));
    assert!(!server.address.contains("literal-key"));
}

#[test]
fn reports_websocket_as_a_server_problem() {
    let server = parse(r#"{"mcpServers":{"old":{"type":"ws","url":"https://example.test"}}}"#);

    assert_eq!(
        server.problem.as_deref(),
        Some("WebSocket servers are not supported")
    );
}

#[test]
fn imports_a_legacy_sse_server_as_an_http_server() {
    let server = parse(r#"{"mcpServers":{"old":{"type":"sse","url":"https://example.test/sse"}}}"#);

    assert_eq!(server.problem, None);
    assert_eq!(server.transport, "http");
    assert_eq!(server.url, "https://example.test/sse");
}

#[test]
fn skips_variables_from_an_unsupported_server() {
    let config = parse_mcp_config(
        r#"{"mcpServers":{"good":{"url":"https://example.test/${A}"},"old":{"type":"ws","url":"https://example.test","headers":{"X-Key":"${B}"}}}}"#,
        &[],
    )
    .unwrap();

    assert_eq!(config.variables, ["A"]);
    assert_eq!(
        config
            .servers
            .iter()
            .find(|server| server.name == "old")
            .and_then(|server| server.problem.as_deref()),
        Some("WebSocket servers are not supported")
    );
}

#[test]
fn keeps_a_variable_used_by_a_valid_and_skipped_server() {
    let config = parse_mcp_config(
        r#"{"mcpServers":{"good":{"url":"https://example.test/${A}"},"old":{"type":"ws","url":"https://example.test","headers":{"X-One":"${A}","X-Two":"${B}"}}}}"#,
        &[],
    )
    .unwrap();

    assert_eq!(config.variables, ["A"]);
}

#[test]
fn only_skipped_servers_need_no_variables() {
    let config = parse_mcp_config(
        r#"{"mcpServers":{"old":{"type":"ws","url":"https://example.test","headers":{"X-Key":"${B}"}}}}"#,
        &[],
    )
    .unwrap();

    assert_eq!(config.variables, Vec::<String>::new());
}

#[test]
fn reports_unknown_keys_as_ignored_notes() {
    let server = parse(
        r#"{"mcpServers":{"docs":{"url":"https://example.test","oauth":{},"cwd":"/tmp","custom":true}}}"#,
    );

    assert!(
        server
            .notes
            .iter()
            .any(|note| note.starts_with("oauth ignored"))
    );
    assert!(
        server
            .notes
            .iter()
            .any(|note| note.starts_with("cwd ignored"))
    );
    assert!(
        server
            .notes
            .iter()
            .any(|note| note.starts_with("custom ignored"))
    );
}

#[test]
fn infers_stdio_when_type_is_missing() {
    let server = parse(r#"{"mcpServers":{"local":{"command":"server"}}}"#);

    assert_eq!(server.transport, "stdio");
    assert!(server.problem.is_none());
}

#[test]
fn rejects_both_top_level_server_keys() {
    let result = parse_mcp_config(r#"{"mcpServers":{},"servers":{}}"#, &[]);

    assert!(matches!(result, Err(McpRuntimeError::InvalidConfig)));
}

#[test]
fn rejects_invalid_json() {
    let result = parse_mcp_config("{", &[]);

    assert!(matches!(result, Err(McpRuntimeError::InvalidConfig)));
}

#[test]
fn rejects_imports_over_the_size_limit() {
    let text = format!(
        r#"{{"mcpServers":{{"docs":{{"command":"{}"}}}}}}"#,
        "x".repeat(MAX_IMPORT_BYTES)
    );

    assert!(matches!(
        parse_mcp_config(&text, &[]),
        Err(McpRuntimeError::InvalidConfig)
    ));
}

#[test]
fn rejects_more_than_thirty_two_servers() {
    let entries = (0..33)
        .map(|index| format!(r#""server-{index}":{{"command":"server"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!(r#"{{"mcpServers":{{{entries}}}}}"#);

    assert!(matches!(
        parse_mcp_config(&text, &[]),
        Err(McpRuntimeError::InvalidConfig)
    ));
}

#[test]
fn reports_a_middle_header_placeholder_as_a_problem() {
    let server = parse(
        r#"{"mcpServers":{"docs":{"url":"https://example.test","headers":{"X-Key":"before-${KEY}-after"}}}}"#,
    );

    assert_eq!(
        server.problem.as_deref(),
        Some("A placeholder in a header cannot be used by Tether.")
    );
}

#[test]
fn unusable_placeholders_block_each_non_url_field() {
    let cases = [
        (
            r#"{"mcpServers":{"bad":{"command":"run-${COMMAND}"}}}"#,
            "A placeholder in the command cannot be used by Tether.",
        ),
        (
            r#"{"mcpServers":{"bad":{"command":"run","args":["--key=${ARG}"]}}}"#,
            "A placeholder in an argument cannot be used by Tether.",
        ),
        (
            r#"{"mcpServers":{"bad":{"command":"run","env":{"KEY":"${ENV}-suffix"}}}}"#,
            "A placeholder in an environment value cannot be used by Tether.",
        ),
        (
            r#"{"mcpServers":{"bad":{"url":"https://example.test","headers":{"Authorization":"${HEADER}-suffix"}}}}"#,
            "A placeholder in a header cannot be used by Tether.",
        ),
        (
            r#"{"mcpServers":{"bad":{"url":"https://example.test","headers":{"X-${HEADER}":"value"}}}}"#,
            "A placeholder in a header cannot be used by Tether.",
        ),
    ];

    for (text, problem) in cases {
        let config = parse_mcp_config(text, &[]).unwrap();
        assert_eq!(config.servers[0].problem.as_deref(), Some(problem));
        assert_eq!(config.variables, Vec::<String>::new());
    }
}

#[test]
fn a_skipped_placeholder_server_does_not_add_variables() {
    let config = parse_mcp_config(
        r#"{"mcpServers":{"bad":{"command":"run-${BAD}"},"good":{"url":"https://example.test/${GOOD}"}}}"#,
        &[],
    )
    .unwrap();

    assert_eq!(config.variables, ["GOOD"]);
    assert_eq!(
        config
            .servers
            .iter()
            .find(|server| server.name == "bad")
            .and_then(|server| server.problem.as_deref()),
        Some("A placeholder in the command cannot be used by Tether.")
    );
}

#[test]
fn normalises_names_and_avoids_saved_and_batch_duplicates() {
    let config = parse_mcp_config(
        r#"{"mcpServers":{" Docs! ":"https://bad","docs":"https://bad","123":"https://bad"}}"#,
        &["docs".to_owned()],
    )
    .unwrap();

    let names = config
        .servers
        .iter()
        .map(|server| server.name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"docs--"));
    assert!(names.contains(&"docs-2"));
    assert!(names.contains(&"server-123"));
}

#[test]
fn ignores_top_level_inputs_with_a_note() {
    let server =
        parse(r#"{"inputs":[{"id":"key"}],"mcpServers":{"docs":{"url":"https://example.test"}}}"#);

    assert!(
        server
            .notes
            .iter()
            .any(|note| note == "inputs ignored: input prompts are not supported")
    );
}
