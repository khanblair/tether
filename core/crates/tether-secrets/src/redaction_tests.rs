//! Planted noncredential strings exercise the log and export redaction policy.

use crate::{Redactor, Secret};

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
