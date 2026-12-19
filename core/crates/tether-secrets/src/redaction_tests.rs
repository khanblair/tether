//! Planted noncredential strings exercise the log and export redaction policy.

use crate::{RedactingWriter, Redactor, Secret, redact_text_for_export};

#[test]
fn known_key_shapes_are_hidden_in_prose() {
    let redactor = Redactor::default();
    for prefix in [
        "sk-ant-",
        "sk-proj-",
        "sk-",
        "AIza",
        "ghp_",
        "github_pat_",
        "gsk_",
    ] {
        let planted = format!("{prefix}abcdefgh12345678");
        let output = redactor.redact(&format!("before {planted} after"));
        assert_eq!(output, "before [REDACTED] after");
        assert!(!output.contains(&planted));
    }
}

#[test]
fn registered_unknown_values_are_hidden() {
    let mut redactor = Redactor::default();
    let planted = Secret::from_text("private-value-12345");
    redactor.register(&planted);
    let output = redactor.redact("request private-value-12345 finished");
    assert_eq!(output, "request [REDACTED] finished");
}

#[test]
fn ordinary_text_is_kept() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("sk-short and a normal answer"),
        "sk-short and a normal answer"
    );
}

#[test]
fn midline_authorization_headers_are_hidden_in_both_quote_styles() {
    let redactor = Redactor::default();
    for quote in ['\'', '"'] {
        let input = format!("curl -H {quote}Authorization: Bearer abc123{quote} https://x");
        let expected = format!("curl -H {quote}[REDACTED]{quote} https://x");
        assert_eq!(redactor.redact(&input), expected);
    }
}

#[test]
fn proxy_authorization_headers_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("curl -H 'Proxy-Authorization: Basic proxy123' https://x"),
        "curl -H '[REDACTED]' https://x"
    );
}

#[test]
fn x_api_key_headers_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("curl -H 'x-api-key: api123' https://x"),
        "curl -H '[REDACTED]' https://x"
    );
}

#[test]
fn cookie_headers_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("curl -H 'Cookie: session=abc123' https://x"),
        "curl -H '[REDACTED]' https://x"
    );
}

#[test]
fn set_cookie_headers_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("curl -H 'Set-Cookie: session=abc123' https://x"),
        "curl -H '[REDACTED]' https://x"
    );
}

#[test]
fn header_words_without_values_are_kept() {
    let redactor = Redactor::default();
    let input = concat!(
        "Bearer and Cookie are ordinary words. ",
        "Authorization: Bearer\n",
        "Proxy-Authorization: Basic\n",
        "x-api-key: \n",
        "Cookie: \n",
        "Set-Cookie: "
    );
    assert_eq!(redactor.redact(input), input);
}

#[test]
fn bare_url_credentials_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("https://url-token-made-up@host.invalid/path"),
        "https://[REDACTED]@host.invalid/path"
    );
}

#[test]
fn ordinary_urls_without_credentials_are_kept() {
    let redactor = Redactor::default();
    let input = "https://host.invalid/path?a=b";
    assert_eq!(redactor.redact(input), input);
}

#[test]
fn google_access_tokens_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("ya29.made-up-google-access-token_12345"),
        "[REDACTED]"
    );
}

#[test]
fn google_access_prefix_without_a_value_is_kept() {
    let redactor = Redactor::default();
    assert_eq!(redactor.redact("ya29."), "ya29.");
}

#[test]
fn google_refresh_tokens_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("1//made-up-google-refresh-token_12345"),
        "[REDACTED]"
    );
}

#[test]
fn google_refresh_prefix_without_a_value_is_kept() {
    let redactor = Redactor::default();
    assert_eq!(redactor.redact("1//"), "1//");
}

#[test]
fn telegram_bot_tokens_are_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghi"),
        "[REDACTED]"
    );
}

#[test]
fn short_telegram_bot_tokens_are_kept() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefgh"),
        "123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefgh"
    );
}

#[test]
fn discord_bot_tokens_are_hidden() {
    let redactor = Redactor::default();
    let token = "M12345678901234567890.abcDEF_1234567890.XyZ_1234567890";
    assert_eq!(redactor.redact(token), "[REDACTED]");
}

#[test]
fn discord_tokens_with_the_wrong_first_character_are_kept() {
    let redactor = Redactor::default();
    let token = "P12345678901234567890.abcDEF_1234567890.XyZ_1234567890";
    assert_eq!(redactor.redact(token), token);
}

#[test]
fn registered_values_of_four_and_seven_characters_are_hidden() {
    for value in ["four", "seven77"] {
        let mut redactor = Redactor::default();
        redactor.register(&Secret::from_text(value));
        assert_eq!(
            redactor.redact(&format!("value={value}")),
            "value=[REDACTED]"
        );
    }
}

#[test]
fn registered_values_shorter_than_four_characters_are_kept() {
    let mut redactor = Redactor::default();
    redactor.register(&Secret::from_text("abc"));
    assert_eq!(redactor.redact("value=abc"), "value=abc");
}

#[test]
fn stream_redaction_keeps_a_midline_header_whole() {
    let prefix = "P".repeat(300);
    let value = "a".repeat(500);
    let input = format!("{prefix}curl -H 'Authorization: Bearer {value}' https://x");
    let split = prefix.len() + 30;
    let expected = format!("{prefix}curl -H '***' https://x");
    assert_stream_shape_split(&input, split, &expected);
}

#[test]
fn stream_redaction_covers_a_split_google_access_token() {
    let token = "ya29.made-up-google-access-token_12345";
    let input = format!("{}{}", "P".repeat(400), token);
    assert_stream_shape_split(&input, input.len() - 7, &format!("{}***", "P".repeat(400)));
}

#[test]
fn stream_redaction_covers_a_split_discord_token() {
    let token = "M12345678901234567890.abcDEF_1234567890.XyZ_1234567890";
    let prefix = "P".repeat(400);
    let input = format!("{prefix} {token}");
    assert_stream_shape_split(&input, input.len() - 9, &format!("{prefix} ***"));
}

#[test]
fn stream_redaction_covers_a_split_url_credential() {
    // The held tail ends inside the user and password, which sit before 300 more characters.
    let prefix = "P".repeat(400);
    let user = format!("{}:{}", "u".repeat(100), "q".repeat(100));
    let after = format!("host.invalid/{}", "z".repeat(300));
    let input = format!("{prefix}https://{user}@{after}");
    let expected = format!("{prefix}https://***@{after}");
    assert_stream_shape_split(&input, input.len() - 5, &expected);
}

#[test]
fn stream_redaction_covers_a_split_telegram_token() {
    let token = format!("123456789:{}", "A".repeat(35));
    let prefix = "P".repeat(400);
    let input = format!("{prefix} {token}");
    assert_stream_shape_split(&input, input.len() - 20, &format!("{prefix} ***"));
}

#[test]
fn stream_redaction_keeps_an_unquoted_midline_header_whole() {
    let prefix = "P".repeat(300);
    let value = "a".repeat(500);
    let input = format!("{prefix}failed Authorization: Bearer {value} end");
    let split = prefix.len() + "failed Authorization: Bearer ".len() + 40;
    assert_stream_shape_split(&input, split, &format!("{prefix}failed ***"));
}

#[test]
fn multibyte_lines_are_kept_without_panicking() {
    let redactor = Redactor::default();
    for line in [
        "你好世界你好世界",
        "😀😀😀😀😀",
        "éééééééééééééééééééé",
        "mixed 你好 😀 é text",
    ] {
        assert_eq!(redactor.redact(line), line);
    }
}

#[test]
fn s7_export_shapes_and_registered_values_are_hidden() {
    let vault_value = Secret::from_text("vault-private-value-12345");
    let mut redactor = Redactor::default();
    redactor.register(&vault_value);
    let input = concat!(
        "ghp_example_token_1234567890 ",
        "sk-ant-example_token_1234567890 ",
        "sk-proj-example_token_1234567890 ",
        "AIzaExampleToken1234567890 ",
        "AKIAIOSFODNN7EXAMPLE ",
        "Authorization: Bearer bearer-example-token ",
        "https://user:password@example.invalid/path ",
        "vault-private-value-12345"
    );
    let output = redact_text_for_export(input, &redactor);
    assert!(!output.contains("ghp_example_token_1234567890"));
    assert!(!output.contains("sk-ant-example_token_1234567890"));
    assert!(!output.contains("AKIAIOSFODNN7EXAMPLE"));
    assert!(!output.contains("password@example.invalid"));
    assert!(!output.contains("vault-private-value-12345"));
}

#[test]
fn s7_redacting_writer_keeps_split_secrets_out_of_sink_chunks() {
    let mut redactor = Redactor::default();
    redactor.register(&Secret::from_text("vault-private-value-12345"));
    let redactor = std::sync::Arc::new(redactor);
    let sink = Vec::new();
    let mut writer = RedactingWriter::new(sink, redactor);
    std::io::Write::write_all(&mut writer, b"prefix vault-private-").unwrap();
    std::io::Write::write_all(&mut writer, b"value-12345 suffix\n").unwrap();
    let sink = writer.into_inner().unwrap();
    let output = String::from_utf8(sink).unwrap();
    assert_eq!(output, "prefix [REDACTED] suffix\n");
    assert!(!output.contains("vault-private-value-12345"));
}

#[test]
fn github_tokens_and_authorization_headers_use_the_process_mask() {
    let token = Secret::from_text("github-token-12345");
    let mut redactor = Redactor::default();
    redactor.register_github_token(&token);
    let output = redactor.redact_github(
        "github-token-12345 x-access-token:github-token-12345\nAuthorization: Basic secret",
    );
    assert_eq!(output, "*** ***\n***");
}

#[test]
fn github_stream_redaction_covers_a_split_token() {
    let token = Secret::from_text("github-token-12345");
    let mut redactor = Redactor::default();
    redactor.register_github_token(&token);
    let redactor = std::sync::Arc::new(redactor);
    let mut stream = redactor.stream();
    let mut output = stream.push("prefix github-token-");
    output.push_str(&stream.push("12345 suffix"));
    output.push_str(&stream.finish());
    assert_eq!(output, "prefix *** suffix");
}

#[test]
fn github_stream_redaction_keeps_every_token_whole_at_chunk_boundaries() {
    const TOKEN: &str = "ghp_test_token_value_1234567890";
    let tail = TOKEN.chars().count();
    for padding_len in [0, 1, tail - 1, tail, tail + 1, 1_000] {
        let padding = "P".repeat(padding_len);
        let input = format!("{padding}{TOKEN}{padding}");
        let expected = format!("{padding}***{padding}");
        let redactor = std::sync::Arc::new({
            let mut redactor = Redactor::default();
            redactor.register_github_token(&Secret::from_text(TOKEN));
            redactor
        });
        assert_streamed(&redactor, &expected, TOKEN, &[input.as_str()]);
        for split in 1..input.len() {
            assert_streamed(
                &redactor,
                &expected,
                TOKEN,
                &[&input[..split], &input[split..]],
            );
        }
        let boundaries = split_boundaries(&input, padding_len, tail);
        let case = StreamCase {
            redactor: &redactor,
            input: &input,
            expected: &expected,
            token: TOKEN,
        };
        assert_three_chunk_splits(&case, &boundaries);
        assert_streamed(
            &redactor,
            &expected,
            TOKEN,
            &input
                .chars()
                .map(|character| character.to_string())
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn github_stream_redaction_covers_base64_and_adjacent_secrets() {
    const TOKEN: &str = "ghp_test_token_value_1234567890";
    const TOKEN_BASE64: &str = "Z2hwX3Rlc3RfdG9rZW5fdmFsdWVfMTIzNDU2Nzg5MA==";
    let first = Secret::from_text(TOKEN);
    let second = Secret::from_text("private-value-12345");
    let mut redactor = Redactor::default();
    redactor.register_github_token(&first);
    redactor.register(&second);
    let redactor = std::sync::Arc::new(redactor);
    let input = format!("{TOKEN}{TOKEN_BASE64}{}", second.expose_text().unwrap());
    let mut stream = redactor.stream();
    let mut pieces = vec![stream.push(&input[..17])];
    pieces.push(stream.push(&input[17..53]));
    pieces.push(stream.push(&input[53..]));
    pieces.push(stream.finish());
    assert_eq!(pieces.concat(), "*********");
    assert!(pieces.iter().all(|piece| !piece.contains(&TOKEN[..6])));
}

#[test]
fn github_stream_redaction_handles_multibyte_cut_and_split_shape() {
    const TOKEN: &str = "ghp_test_token_value_1234567890";
    let input = format!("é{}{}é", "P".repeat(20), TOKEN);
    let mut redactor = Redactor::default();
    redactor.register_github_token(&Secret::from_text(TOKEN));
    let redactor = std::sync::Arc::new(redactor);
    let mut stream = redactor.stream();
    let token_start = input.find(TOKEN).unwrap();
    let mut output = stream.push(&input[..token_start + 5]);
    output.push_str(&stream.push(&input[token_start + 5..]));
    output.push_str(&stream.finish());
    assert_eq!(output, format!("é{}***é", "P".repeat(20)));
}

fn assert_streamed(
    redactor: &std::sync::Arc<Redactor>,
    expected: &str,
    token: &str,
    chunks: &[&str],
) {
    let mut stream = redactor.stream();
    let mut pieces = chunks
        .iter()
        .map(|chunk| stream.push(chunk))
        .collect::<Vec<_>>();
    pieces.push(stream.finish());
    assert_eq!(pieces.concat(), expected);
    assert!(pieces.iter().all(|piece| !piece.contains(&token[..6])));
}

fn split_boundaries(input: &str, padding_len: usize, token_len: usize) -> Vec<usize> {
    if padding_len <= token_len + 1 {
        return (1..input.len()).collect();
    }
    let start = padding_len.saturating_sub(1);
    let end = (padding_len + token_len + 1).min(input.len() - 1);
    (start..=end).collect()
}

struct StreamCase<'a> {
    redactor: &'a std::sync::Arc<Redactor>,
    input: &'a str,
    expected: &'a str,
    token: &'a str,
}

fn assert_three_chunk_splits(case: &StreamCase<'_>, boundaries: &[usize]) {
    for first in boundaries.iter().copied() {
        for second in boundaries.iter().copied() {
            assert_three_chunk_split(case, first, second);
        }
    }
}

fn assert_three_chunk_split(case: &StreamCase<'_>, first: usize, second: usize) {
    if second <= first {
        return;
    }
    assert_streamed(
        case.redactor,
        case.expected,
        case.token,
        &[
            &case.input[..first],
            &case.input[first..second],
            &case.input[second..],
        ],
    );
}

fn assert_stream_shape_split(input: &str, split: usize, expected: &str) {
    let redactor = std::sync::Arc::new(Redactor::default());
    let mut stream = redactor.stream();
    let mut output = stream.push(&input[..split]);
    output.push_str(&stream.push(&input[split..]));
    output.push_str(&stream.finish());
    assert_eq!(output, expected);
}

#[test]
fn an_unquoted_midline_header_is_hidden_to_the_end_of_the_line() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("request failed Authorization: Bearer abc123def456 and more"),
        "request failed [REDACTED]"
    );
    assert_eq!(
        redactor.redact("x Authorization: Basic dXNlcjpwYXNz tail\nnext line"),
        "x [REDACTED]\nnext line"
    );
    assert_eq!(
        redactor.redact("see Cookie: sid=abc; other=xyz end"),
        "see [REDACTED]"
    );
    assert_eq!(
        redactor.redact("sent x-api-key: abc123def456 then more"),
        "sent [REDACTED] then more"
    );
}

#[test]
fn a_url_with_credentials_after_a_clean_url_is_still_hidden() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("first https://example.com/ok then https://user:pass@host.test/x"),
        "first https://example.com/ok then https://[REDACTED]@host.test/x"
    );
    assert_eq!(
        redactor.redact("first https://example.com/ok then https://tok123456789@host.test/x"),
        "first https://example.com/ok then https://[REDACTED]@host.test/x"
    );
}

#[test]
fn an_at_sign_in_a_url_path_or_query_is_not_a_credential() {
    let redactor = Redactor::default();
    for input in [
        "https://registry.npmjs.org/@types/node/-/node.tgz",
        "http://localhost:3000/@vite/client",
        "https://example.org/x?email=a@b.com",
        "https://cdn.example/npm/@scope/pkg#a@b",
        "clone ssh://git@github.com/owner/repo.git",
    ] {
        assert_eq!(redactor.redact(input), input);
    }
}

#[test]
fn only_the_authority_is_masked_when_the_path_also_has_an_at_sign() {
    let redactor = Redactor::default();
    assert_eq!(
        redactor.redact("https://user:pass@host.test/@scope/pkg"),
        "https://[REDACTED]@host.test/@scope/pkg"
    );
}
