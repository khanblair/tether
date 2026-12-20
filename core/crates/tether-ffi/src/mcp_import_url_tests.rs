use super::super::{ParsedServer, parse_mcp_config};

fn parse(text: &str) -> ParsedServer {
    parse_mcp_config(text, &[]).unwrap().servers.remove(0)
}

#[test]
fn decodes_a_percent_encoded_url_secret_once() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?api_key=abc%2Fdef%3D"}}}"#,
    );

    assert_eq!(server.url, "https://example.test/mcp?api_key=${API_KEY}");
    assert_eq!(server.url_secrets[0].value.as_deref(), Some("abc/def="));
    assert!(server.problem.is_none());
}

#[test]
fn gives_duplicate_sanitized_url_names_unique_suffixes() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?api-key=one&api_key=two"}}}"#,
    );

    assert_eq!(server.url_secrets[0].name, "API_KEY");
    assert_eq!(server.url_secrets[1].name, "API_KEY_2");
    assert!(
        server
            .url
            .ends_with("api-key=${API_KEY}&api_key=${API_KEY_2}")
    );
}

#[test]
fn avoids_a_header_slot_name_when_making_a_url_slot() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?api_key=one","headers":{"API_KEY":"header"}}}}"#,
    );

    assert_eq!(server.url_secrets[0].name, "API_KEY_2");
    assert!(server.url.ends_with("api_key=${API_KEY_2}"));
}

#[test]
fn refuses_a_server_with_a_ninth_url_key() {
    let query = (1..=9)
        .map(|index| format!("key{index}=value{index}"))
        .collect::<Vec<_>>()
        .join("&");
    let text =
        format!(r#"{{"mcpServers":{{"remote":{{"url":"https://example.test/mcp?{query}"}}}}}}"#);
    let server = parse(&text);

    assert_eq!(server.url_secrets.len(), 8);
    assert!(server.url.contains("key8=${KEY8}"));
    assert!(server.url.contains("key9=value9"));
    assert!(server.address.contains("key9=<redacted>"));
    assert!(server.notes.iter().any(|note| note == "key in the URL"));
    assert!(server.problem.is_some());
}

#[test]
fn refuses_a_server_with_an_invalid_utf8_url_key() {
    let server = parse(r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?token=%FF"}}}"#);

    assert!(server.url_secrets.is_empty());
    assert!(server.url.ends_with("token=%FF"));
    assert!(server.address.ends_with("token=<redacted>"));
    assert!(server.notes.iter().any(|note| note == "key in the URL"));
    assert!(server.problem.is_some());
}

#[test]
fn refuses_a_server_with_a_control_or_oversized_url_key() {
    let oversized = "a".repeat(4097);
    let text = format!(
        r#"{{"mcpServers":{{"remote":{{"url":"https://example.test/mcp?token=%0A&api_key={oversized}"}}}}}}"#
    );
    let server = parse(&text);

    assert!(server.url_secrets.is_empty());
    assert!(server.url.contains("token=%0A"));
    assert!(server.url.contains("api_key="));
    assert!(server.address.contains("token=<redacted>"));
    assert!(server.address.contains("api_key=<redacted>"));
    assert!(server.problem.is_some());
}

#[test]
fn leaves_non_key_and_empty_query_values_untouched() {
    let server =
        parse(r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?mode=fast&token="}}}"#);

    assert!(server.url_secrets.is_empty());
    assert!(server.address.ends_with("mode=fast&token="));
    assert!(!server.notes.iter().any(|note| note == "key in the URL"));
}

#[test]
fn does_not_handle_key_like_text_in_a_path_or_fragment() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/token/literal#api_key=fragment"}}}"#,
    );

    assert!(server.url_secrets.is_empty());
    assert_eq!(server.address, server.url);
    assert!(!server.notes.iter().any(|note| note == "key in the URL"));
}

#[test]
fn a_percent_encoded_key_name_is_still_a_secret() {
    let server =
        parse(r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp?%74oken=abc"}}}"#);

    assert_eq!(server.url, "https://example.test/mcp?%74oken=${TOKEN}");
    assert_eq!(server.url_secrets[0].value.as_deref(), Some("abc"));
    assert!(server.problem.is_none());
}

#[test]
fn a_percent_encoded_key_name_is_redacted_when_it_cannot_be_stored() {
    let query = (1..=8)
        .map(|index| format!("key{index}=value{index}"))
        .collect::<Vec<_>>()
        .join("&");
    let text = format!(
        r#"{{"mcpServers":{{"remote":{{"url":"https://example.test/mcp?{query}&%74oken=ninth"}}}}}}"#
    );
    let server = parse(&text);

    assert!(server.address.contains("%74oken=<redacted>"));
    assert!(!server.address.contains("ninth"));
    assert!(server.problem.is_some());
}

#[test]
fn a_placeholder_that_cannot_be_used_blocks_the_server_and_stays_in_the_url() {
    for placeholder in ["${API-KEY}", "${config:apiKey}"] {
        let text = format!(
            r#"{{"mcpServers":{{"remote":{{"url":"https://example.test/{placeholder}/mcp"}}}}}}"#
        );
        let server = parse(&text);

        assert!(server.problem.is_some());
        assert!(server.url.contains(placeholder));
    }
}

#[test]
fn credential_prefixes_in_path_segments_become_url_secrets() {
    for (index, key) in [
        "sk-ant-aaaaaaaaaaaaaa",
        "ghp_aaaaaaaaaaaaaaaa",
        "AIzaaaaaaaaaaaaaaaaa",
    ]
    .into_iter()
    .enumerate()
    {
        let text = format!(
            r#"{{"mcpServers":{{"remote{index}":{{"url":"https://example.test/mcp/{key}/tools"}}}}}}"#
        );
        let server = parse(&text);

        assert!(server.url.contains("/mcp/${path_key}/tools"));
        assert_eq!(server.url_secrets[0].value.as_deref(), Some(key));
        assert!(
            server
                .notes
                .iter()
                .any(|note| note == "key in the URL path was saved as a secret")
        );
    }
}

#[test]
fn short_or_non_key_path_segments_stay_unchanged() {
    for (index, segment) in ["sk-learn", "v1", "sk-aaaaaaaaaaaaaaaa"]
        .into_iter()
        .enumerate()
    {
        let text = format!(
            r#"{{"mcpServers":{{"remote{index}":{{"url":"https://example.test/mcp/{segment}"}}}}}}"#
        );
        let server = parse(&text);

        assert!(server.url.ends_with(&format!("/mcp/{segment}")));
        assert!(server.url_secrets.is_empty());
    }
}

#[test]
fn percent_encoded_path_segments_are_decoded_before_the_check() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp/%73k-ant-aaaaaaaaaaaaaa/tools"}}}"#,
    );

    assert_eq!(server.url, "https://example.test/mcp/${path_key}/tools");
    assert_eq!(
        server.url_secrets[0].value.as_deref(),
        Some("sk-ant-aaaaaaaaaaaaaa")
    );
}

#[test]
fn a_path_key_counts_towards_the_eight_url_secret_limit() {
    let query = (1..=8)
        .map(|index| format!("key{index}=value{index}"))
        .collect::<Vec<_>>()
        .join("&");
    let text = format!(
        r#"{{"mcpServers":{{"remote":{{"url":"https://example.test/mcp/sk-ant-aaaaaaaaaaaaaa?{query}"}}}}}}"#
    );
    let server = parse(&text);

    assert_eq!(server.url_secrets.len(), 8);
    assert!(server.url.contains("sk-ant-aaaaaaaaaaaaaa"));
    assert!(server.problem.is_some());
}

#[test]
fn a_url_fragment_is_removed_before_the_query_pass() {
    let server = parse(
        r#"{"mcpServers":{"remote":{"url":"https://example.test/mcp#fragment?token=literal"}}}"#,
    );

    assert_eq!(server.url, "https://example.test/mcp");
    assert!(server.url_secrets.is_empty());
    assert!(
        server
            .notes
            .iter()
            .any(|note| note == "a part after # was removed because it is never sent")
    );
}
