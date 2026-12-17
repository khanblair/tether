use super::*;

fn run(text: &str, bold: bool, italic: bool, code: bool, link: Option<&str>) -> Inline {
    Inline {
        text: text.into(),
        bold,
        italic,
        code,
        link: link.map(str::to_owned),
    }
}

#[test]
fn parses_basic_marks_and_code() {
    let actual = parse_inlines("**bold** *italic* ***both*** `code`");

    let expected = vec![
        run("bold", true, false, false, None),
        run(" ", false, false, false, None),
        run("italic", false, true, false, None),
        run(" ", false, false, false, None),
        run("both", true, true, false, None),
        run(" ", false, false, false, None),
        run("code", false, false, true, None),
    ];

    assert_eq!(actual, expected);
}

#[test]
fn parses_nested_marks() {
    let actual = parse_inlines("**bold _and italic_**");

    let expected = vec![
        run("bold ", true, false, false, None),
        run("and italic", true, true, false, None),
    ];

    assert_eq!(actual, expected);
}

#[test]
fn parses_links_and_images() {
    let actual = parse_inlines("[site](https://example.com) ![photo](image.png)");

    let expected = vec![
        run("site", false, false, false, Some("https://example.com")),
        run(" ", false, false, false, None),
        run("photo", false, false, false, None),
    ];

    assert_eq!(actual, expected);
}

#[test]
fn parses_escaped_markers() {
    let actual = parse_inlines(r"\*literal\_ \[text\]");

    let expected = vec![run("*literal_ [text]", false, false, false, None)];

    assert_eq!(actual, expected);
}

#[test]
fn keeps_unmatched_markers_literal() {
    let actual = parse_inlines("**plain _text");

    let expected = vec![run("**plain _text", false, false, false, None)];

    assert_eq!(actual, expected);
}

#[test]
fn handles_empty_and_multibyte_text() {
    let empty = parse_inlines("");
    let multibyte = parse_inlines("Café 🙂 東京");

    assert!(empty.is_empty());
    assert_eq!(multibyte, vec![run("Café 🙂 東京", false, false, false, None)]);
}

#[test]
fn parses_every_char_boundary_prefix_without_panicking() {
    let sample = "# Café 🙂 **bold _嵌套_** [link](url) ![图](img) `code`";
    let mut prefixes = Vec::new();
    prefixes.push("");
    prefixes.extend(sample.char_indices().map(|(index, _)| &sample[..index]));
    prefixes.push(sample);

    for prefix in prefixes {
        let _ = parse_inlines(prefix);
    }

    assert_eq!(parse_inlines(sample).len(), 9);
}
