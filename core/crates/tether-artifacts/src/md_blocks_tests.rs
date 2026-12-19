use super::*;

fn text(block: &Block) -> String {
    match block {
        Block::Heading { inlines, .. }
        | Block::Paragraph(inlines)
        | Block::Bullet { inlines, .. }
        | Block::Numbered { inlines, .. }
        | Block::Quote(inlines) => inlines.iter().map(|inline| inline.text.as_str()).collect(),
        _ => String::new(),
    }
}

#[test]
fn parses_all_heading_levels() {
    let actual = parse_blocks("# one\n## two\n### three\n#### four\n##### five\n###### six");

    let levels = actual
        .iter()
        .map(|block| match block {
            Block::Heading { level, .. } => *level,
            _ => 0,
        })
        .collect::<Vec<_>>();

    assert_eq!(levels, [1, 2, 3, 4, 5, 6]);
}

#[test]
fn joins_paragraph_lines() {
    let actual = parse_blocks("first line\nsecond line\n\nthird");

    assert_eq!(text(&actual[0]), "first line second line");
    assert_eq!(text(&actual[1]), "third");
}

#[test]
fn caps_bullet_and_numbered_list_levels() {
    let actual = parse_blocks("- zero\n  - one\n    - two\n      - capped\n1. number\n  1) nested");

    let levels = actual
        .iter()
        .map(|block| match block {
            Block::Bullet { level, .. } | Block::Numbered { level, .. } => *level,
            _ => 9,
        })
        .collect::<Vec<_>>();

    assert_eq!(levels, [0, 1, 2, 2, 0, 1]);
}

#[test]
fn keeps_an_indented_line_in_the_list_item() {
    let actual = parse_blocks("- first\n  continued text");

    assert_eq!(text(&actual[0]), "first continued text");
    assert_eq!(actual.len(), 1);
}

#[test]
fn parses_mixed_nested_lists() {
    let actual = parse_blocks("- bullet\n  1. number\n    + another bullet");

    assert!(matches!(actual[0], Block::Bullet { level: 0, .. }));
    assert!(matches!(
        actual[1],
        Block::Numbered {
            level: 1,
            number: 1,
            ..
        }
    ));
    assert!(matches!(actual[2], Block::Bullet { level: 2, .. }));
}

#[test]
fn parses_quotes() {
    let actual = parse_blocks("> first\n> second");

    assert_eq!(text(&actual[0]), "first second");
}

#[test]
fn parses_fenced_code_with_and_without_language() {
    let actual = parse_blocks("```rust\nfn main() {}\n```\n\n~~~\nhello\n~~~");

    assert_eq!(
        actual[0],
        Block::Code {
            language: Some("rust".into()),
            text: "fn main() {}".into(),
        }
    );
    assert_eq!(
        actual[1],
        Block::Code {
            language: None,
            text: "hello".into(),
        }
    );
}

#[test]
fn unclosed_fence_runs_to_the_end() {
    let actual = parse_blocks("```\nfirst\nsecond");

    assert_eq!(
        actual,
        vec![Block::Code {
            language: None,
            text: "first\nsecond".into(),
        }]
    );
}

#[test]
fn parses_tables_with_alignment_and_short_rows() {
    let actual = parse_blocks("| A | B |\n| :--- | ---: |\n| one |");

    assert!(matches!(actual[0], Block::Table { .. }));
    if let Block::Table { header, rows } = &actual[0] {
        assert_eq!(header.len(), 2);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].len(), 1);
    }
}

#[test]
fn missing_table_separator_stays_a_paragraph() {
    let actual = parse_blocks("| A | B |\n| one | two |");

    assert!(matches!(actual[0], Block::Paragraph(_)));
    assert_eq!(text(&actual[0]), "| A | B | | one | two |");
}

#[test]
fn parses_a_rule() {
    let actual = parse_blocks("before\n\n***\n\nafter");

    assert!(matches!(actual[1], Block::Rule));
}

#[test]
fn handles_crlf_empty_and_multibyte_input() {
    let crlf = parse_blocks("# Café\r\n\r\n🙂");
    let empty = parse_blocks("");

    assert_eq!(crlf.len(), 2);
    assert_eq!(empty.len(), 0);
    assert_eq!(text(&crlf[1]), "🙂");
}

#[test]
fn scans_a_large_unmatched_inline_paragraph_quickly() {
    let markdown = "[".repeat(300_000);
    let started = std::time::Instant::now();

    let blocks = parse_blocks(&markdown);

    assert_eq!(blocks.len(), 1);
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}
