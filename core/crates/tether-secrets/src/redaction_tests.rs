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
