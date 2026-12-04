use super::{HighlightKindView, highlight_bytes, highlight_text};

fn has_kind(lines: &[super::HighlightLineView], kind: HighlightKindView) -> bool {
    lines
        .iter()
        .any(|line| line.spans.iter().any(|span| span.kind == kind))
}

#[test]
fn highlights_rust_kotlin_typescript_and_python() {
    let samples = [
        ("main.rs", "fn main() { let count = 42; // note\n}"),
        ("Main.kt", "fun main() { val count = 42; // note\n}"),
        ("main.ts", "const count: number = 42; // note\n"),
        ("main.py", "def main():\n    value = 42 # note\n"),
    ];

    for (path, source) in samples {
        let lines = highlight_text(path.to_owned(), source.to_owned());
        assert!(has_kind(&lines, HighlightKindView::Number), "{path}");
        assert!(has_kind(&lines, HighlightKindView::Comment), "{path}");
    }
    assert!(has_kind(
        &highlight_text("main.rs".into(), samples[0].1.into()),
        HighlightKindView::Function
    ));
}

#[test]
fn unknown_language_is_plain_and_line_cap_is_reported() {
    let unknown = highlight_text("notes.unknown".into(), "let value = 1;".into());
    assert!(unknown.iter().all(|line| line.spans.is_empty()));

    let source = "value = 1\n".repeat(10_001);
    let lines = highlight_text("notes.txt".into(), source);
    assert_eq!(lines.len(), 10_000);
    assert!(lines.last().expect("last line").truncated);
    assert!(lines.iter().all(|line| line.spans.is_empty()));
}

#[test]
fn invalid_utf8_is_returned_as_plain_text() {
    let lines = highlight_bytes(std::path::Path::new("main.rs"), b"let value = \xff;\n");

    assert_eq!(lines.len(), 1);
}

#[test]
fn five_thousand_lines_stay_within_the_debug_budget() {
    let source = "fn main() { let value = 42; }\n".repeat(5_000);
    let start = std::time::Instant::now();
    let lines = highlight_text("main.rs".into(), source);
    let elapsed = start.elapsed();
    let limit = if cfg!(debug_assertions) {
        std::time::Duration::from_secs(3)
    } else {
        std::time::Duration::from_millis(300)
    };

    assert_eq!(lines.len(), 5_000);
    assert!(elapsed < limit, "highlighting took {elapsed:?}");
}
