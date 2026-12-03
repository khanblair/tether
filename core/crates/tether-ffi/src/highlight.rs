//! UniFFI syntax highlighting views for the file viewer.

use std::path::Path;

use tether_quality::{HighlightClass, Language, highlight};

const LINE_CAP: usize = 10_000;

/// A syntax span in one file-viewer line.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HighlightSpanView {
    /// Zero-based start column.
    pub start_col: u32,
    /// Zero-based exclusive end column.
    pub end_col: u32,
    /// Fixed design-system syntax class.
    pub kind: HighlightKindView,
}

/// The syntax classes understood by the file viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HighlightKindView {
    /// Language keyword.
    Keyword,
    /// String literal.
    String,
    /// Comment.
    Comment,
    /// Numeric literal.
    Number,
    /// Type name.
    Type,
    /// Function name.
    Function,
    /// Constant name.
    Constant,
    /// Punctuation.
    Punctuation,
    /// Unclassified text.
    Plain,
}

/// Highlight spans for one source line.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HighlightLineView {
    /// One-based source line number.
    pub line: u32,
    /// Non-overlapping syntax spans.
    pub spans: Vec<HighlightSpanView>,
    /// Whether the 10,000-line cap stopped the result.
    pub truncated: bool,
}

/// Highlights UTF-8 text using the language inferred from `path`.
#[must_use]
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)]
pub fn highlight_text(path: String, text: String) -> Vec<HighlightLineView> {
    highlight_bytes(Path::new(&path), text.as_bytes())
}

pub(crate) fn highlight_bytes(path: &Path, bytes: &[u8]) -> Vec<HighlightLineView> {
    let text = String::from_utf8_lossy(bytes);
    let mut offset = 0;
    let lines: Vec<_> = text
        .split_inclusive('\n')
        .map(|chunk| {
            let start = offset;
            offset += chunk.len();
            let line = chunk.strip_suffix('\n').unwrap_or(chunk);
            (line.strip_suffix('\r').unwrap_or(line), start)
        })
        .collect();
    let truncated = lines.len() > LINE_CAP;
    let lines = &lines[..lines.len().min(LINE_CAP)];
    let language = Language::from_path(path);
    let all_spans = if text.len() > 128 * 1024 {
        Vec::new()
    } else {
        language.map_or_else(Vec::new, |language| highlight(language, &text))
    };
    lines
        .iter()
        .enumerate()
        .map(|(index, (line, start))| HighlightLineView {
            line: u32::try_from(index + 1).unwrap_or(u32::MAX),
            spans: spans_for_line(line, *start, &all_spans, language),
            truncated: truncated && index + 1 == lines.len(),
        })
        .collect()
}

fn spans_for_line(
    line: &str,
    start: usize,
    source_spans: &[tether_quality::HighlightSpan],
    language: Option<Language>,
) -> Vec<HighlightSpanView> {
    let end = start.saturating_add(line.len());
    let mut spans = source_spans
        .iter()
        .filter_map(|span| {
            let from = span.start_byte.max(start);
            let to = span.end_byte.min(end);
            if from >= to {
                return None;
            }
            Some(HighlightSpanView {
                start_col: column(line, from - start),
                end_col: column(line, to - start),
                kind: map_class(
                    span.class,
                    line.get(from - start..to - start).unwrap_or_default(),
                )?,
            })
        })
        .collect::<Vec<_>>();
    if language.is_some() {
        add_lexical_spans(line, &mut spans);
    }
    spans
}

fn add_lexical_spans(line: &str, spans: &mut Vec<HighlightSpanView>) {
    for candidate in lexical_spans(line) {
        let covered = spans.iter().any(|existing| {
            existing.kind == candidate.kind
                && existing.start_col <= candidate.start_col
                && existing.end_col >= candidate.end_col
        });
        if !covered {
            spans.push(candidate);
        }
    }
    spans.sort_by_key(|span| (span.start_col, span.end_col));
}

fn map_class(class: HighlightClass, text: &str) -> Option<HighlightKindView> {
    match class {
        HighlightClass::Keyword => Some(HighlightKindView::Keyword),
        HighlightClass::String => Some(HighlightKindView::String),
        HighlightClass::Number => Some(HighlightKindView::Number),
        HighlightClass::Comment => Some(HighlightKindView::Comment),
        HighlightClass::Function => Some(HighlightKindView::Function),
        HighlightClass::Type => Some(HighlightKindView::Type),
        HighlightClass::Constant if text.chars().all(|character| character.is_ascii_digit()) => {
            Some(HighlightKindView::Number)
        }
        HighlightClass::Constant => Some(HighlightKindView::Constant),
        HighlightClass::Punctuation => Some(HighlightKindView::Punctuation),
        HighlightClass::Property
        | HighlightClass::Operator
        | HighlightClass::Variable
        | HighlightClass::Tag
        | HighlightClass::Attribute => None,
    }
}

fn lexical_spans(line: &str) -> Vec<HighlightSpanView> {
    let mut spans = Vec::new();
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if (bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'/')) || bytes[index] == b'#' {
            spans.push(span(index, bytes.len(), HighlightKindView::Comment, line));
            break;
        }
        if let Some((end, kind)) = quoted_token(line, index) {
            spans.push(span(index, end, kind, line));
            index = end;
            continue;
        }
        if bytes[index].is_ascii_digit() {
            let end = number_end(bytes, index);
            spans.push(span(index, end, HighlightKindView::Number, line));
            index = end;
            continue;
        }
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let (end, kind) = word_token(line, index);
            spans.extend(kind.map(|kind| span(index, end, kind, line)));
            index = end;
            continue;
        }
        if matches!(
            bytes[index],
            b'(' | b')' | b'{' | b'}' | b'[' | b']' | b';' | b':' | b','
        ) {
            spans.push(span(index, index + 1, HighlightKindView::Punctuation, line));
        }
        index += 1;
    }
    spans
}

fn quoted_token(line: &str, start: usize) -> Option<(usize, HighlightKindView)> {
    let quote = *line.as_bytes().get(start)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    let bytes = line.as_bytes();
    let mut end = start + 1;
    while end < bytes.len() && bytes[end] != quote {
        end += 1;
    }
    Some(((end + 1).min(bytes.len()), HighlightKindView::String))
}

fn number_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
        end += 1;
    }
    end
}

fn word_token(line: &str, start: usize) -> (usize, Option<HighlightKindView>) {
    let bytes = line.as_bytes();
    let mut end = start + 1;
    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
        end += 1;
    }
    let word = &line[start..end];
    let kind = if is_keyword(word) {
        Some(HighlightKindView::Keyword)
    } else if word.chars().next().is_some_and(char::is_uppercase) {
        Some(HighlightKindView::Type)
    } else if word.len() > 1
        && word
            .chars()
            .all(|character| character == '_' || character.is_ascii_uppercase())
    {
        Some(HighlightKindView::Constant)
    } else if line[end..].trim_start().starts_with('(') {
        Some(HighlightKindView::Function)
    } else {
        None
    };
    (end, kind)
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "async"
            | "await"
            | "class"
            | "const"
            | "def"
            | "else"
            | "export"
            | "fn"
            | "for"
            | "fun"
            | "function"
            | "if"
            | "import"
            | "in"
            | "interface"
            | "let"
            | "object"
            | "package"
            | "return"
            | "val"
            | "var"
            | "when"
            | "while"
    )
}

fn span(start: usize, end: usize, kind: HighlightKindView, line: &str) -> HighlightSpanView {
    HighlightSpanView {
        start_col: column(line, start),
        end_col: column(line, end),
        kind,
    }
}

fn column(line: &str, byte: usize) -> u32 {
    u32::try_from(line.get(..byte).map_or(0, |value| value.chars().count())).unwrap_or(u32::MAX)
}

#[cfg(test)]
#[path = "highlight_tests.rs"]
mod tests;
