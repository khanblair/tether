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
    assert_eq!(
        multibyte,
        vec![run("Café 🙂 東京", false, false, false, None)]
    );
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

#[test]
fn scans_repeated_unmatched_openers_quickly() {
    let inputs = [
        "[".repeat(300_000),
        "![".repeat(300_000),
        "[x](".repeat(300_000),
        "*".repeat(300_000),
        "**".repeat(150_000),
        "_".repeat(300_000),
        "__".repeat(150_000),
        "~".repeat(300_000),
        "`a".repeat(150_000),
    ];
    let started = std::time::Instant::now();

    for input in &inputs {
        let _ = parse_inlines(input);
    }

    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

#[test]
fn deeply_nested_markers_do_not_overflow_the_stack() {
    let text = format!("{}x{}", "*_".repeat(50_000), "_*".repeat(50_000));

    let inlines = parse_inlines(&text);

    let joined = inlines
        .iter()
        .map(|inline| inline.text.as_str())
        .collect::<String>();
    assert!(joined.contains('x'));
}

#[test]
fn emphasis_nests_a_few_levels_deep_as_before() {
    let inlines = parse_inlines("**a *b* c**");

    let shape = inlines
        .iter()
        .map(|inline| (inline.text.as_str(), inline.bold, inline.italic))
        .collect::<Vec<_>>();
    assert_eq!(
        shape,
        [("a ", true, false), ("b", true, true), (" c", true, false)]
    );
}

#[test]
fn mixed_unmatched_markers_finish_within_the_step_budget() {
    let source = "*a_b**c__d***e";
    for repeat in [200, 2_000] {
        let input = source.repeat(repeat);
        let started = std::time::Instant::now();

        let result = parse_inlines(&input);
        let plain = result
            .iter()
            .map(|inline| inline.text.as_str())
            .collect::<String>();

        assert!(!result.is_empty());
        // A loose bound: it guards against a blowup, and a loaded machine must not fail it.
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        for letter in ['a', 'b', 'c', 'd', 'e'] {
            assert!(plain.contains(letter));
        }
    }
}

#[test]
fn mixed_emphasis_keeps_its_existing_run_shape() {
    let actual = parse_inlines("**bold _it_ text** and *em*");

    let expected = vec![
        run("bold ", true, false, false, None),
        run("it", true, true, false, None),
        run(" text", true, false, false, None),
        run(" and ", false, false, false, None),
        run("em", false, true, false, None),
    ];

    assert_eq!(actual, expected);
}

#[test]
fn a_large_valid_inline_document_reaches_its_last_line() {
    let mut input = "**a** _b_ `code`\n".repeat(2_000);
    input.push_str("**last** _last_ `lastcode`");

    let result = parse_inlines(&input);

    assert!(
        result
            .iter()
            .any(|inline| inline.text == "last" && inline.bold)
    );
    assert!(
        result
            .iter()
            .any(|inline| inline.text == "last" && inline.italic)
    );
    assert!(
        result
            .iter()
            .any(|inline| inline.text == "lastcode" && inline.code)
    );
}
