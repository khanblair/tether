pub(crate) const PREFIXES: &[&str] = &[
    "sk-ant-",
    "sk-proj-",
    "sk-",
    "AIza",
    "ghp_",
    "github_pat_",
    "gsk_",
    "AKIA",
    "ASIA",
];

/// Returns whether text starts with a known credential prefix.
///
/// Other crates include this file by path, and there the function is not reachable or used,
/// so the two lints are allowed here.
#[allow(dead_code, unreachable_pub)]
#[must_use]
pub fn starts_with_credential_prefix(text: &str) -> bool {
    PREFIXES.iter().any(|prefix| text.starts_with(prefix))
}
