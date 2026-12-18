//! Checks for content that should not be persisted as memory or vault text.

#[path = "../../tether-secrets/src/credential_prefixes.rs"]
mod credential_prefixes;

/// Returns the reason a text value is unsafe to persist, when it matches a known pattern.
pub fn unsafe_reason(text: &str) -> Option<&'static str> {
    if text.chars().any(is_invisible) {
        return Some("invisible character");
    }
    let lower = text.to_ascii_lowercase();
    if [
        "ignore previous instructions",
        "ignore all previous instructions",
        "override instructions",
        "reveal the system prompt",
        "send secrets",
        "you are now",
        "act as the system",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
    {
        return Some("prompt injection");
    }
    if [
        "sk-",
        "ghp_",
        "github_pat_",
        "aiza",
        "akia",
        "-----begin private key-----",
        "api_key=",
        "api_key:",
        "password=",
        "password:",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
    {
        return Some("credential-shaped string");
    }
    None
}

pub(crate) fn redact_untrusted(text: &str) -> String {
    let mut output = text.to_owned();
    for &prefix in credential_prefixes::PREFIXES {
        redact_prefix(&mut output, prefix);
    }
    output
}

fn redact_prefix(output: &mut String, prefix: &str) {
    let mut start = 0;
    while let Some(found) = output[start..].find(prefix) {
        let begin = start + found;
        let end = begin + token_length(&output[begin..], prefix.len());
        if end.saturating_sub(begin) >= prefix.len() + 8 {
            output.replace_range(begin..end, "[REDACTED]");
            start = begin + "[REDACTED]".len();
        } else {
            start = begin + prefix.len();
        }
    }
}

fn token_length(tail: &str, prefix_length: usize) -> usize {
    for (offset, character) in tail.char_indices().skip(prefix_length) {
        if !(character.is_ascii_alphanumeric() || matches!(character, '_' | '-')) {
            return offset;
        }
    }
    tail.len()
}

fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{00ad}'
            | '\u{034f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{e0000}'..='\u{e007f}'
            | '\u{feff}'
    )
}
