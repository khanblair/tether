//! Checks for content that should not be persisted as memory or vault text.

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

fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    )
}
