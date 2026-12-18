use crate::unsafe_reason;

#[test]
fn memory_rejects_unicode_tag_characters() {
    let text = "visible \u{e0000} text";

    assert_eq!(unsafe_reason(text), Some("invisible character"));
}

#[test]
fn memory_rejects_soft_hyphen() {
    assert_eq!(
        unsafe_reason("visible\u{00ad}text"),
        Some("invisible character")
    );
}

#[test]
fn memory_rejects_combining_grapheme_joiner() {
    assert_eq!(
        unsafe_reason("visible\u{034f}text"),
        Some("invisible character")
    );
}

#[test]
fn memory_keeps_plain_accented_text() {
    assert_eq!(unsafe_reason("café 日本語"), None);
}
