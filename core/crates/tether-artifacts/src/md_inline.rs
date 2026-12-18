use crate::md_scan::ScanIndex;
use std::cell::Cell;

/// One run of text with its marks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inline {
    /// Text in this run.
    pub text: String,
    /// Whether the run is bold.
    pub bold: bool,
    /// Whether the run is italic.
    pub italic: bool,
    /// Whether the run is inline code.
    pub code: bool,
    /// Link destination for the run, when present.
    pub link: Option<String>,
}

#[derive(Clone, Copy, Default)]
struct Marks {
    bold: bool,
    italic: bool,
    code: bool,
    /// How many emphasis ranges are open around this text.
    depth: u8,
}

/// Emphasis nests this deep at most. A deeper marker is plain text, so a body full of unmatched
/// markers cannot overflow the stack.
const MAX_EMPHASIS_DEPTH: u8 = 16;

struct Ctx<'a> {
    scan: &'a ScanIndex,
    steps: &'a Cell<usize>,
}

/// Parses the supported inline Markdown without returning an error.
#[must_use]
pub fn parse_inlines(text: &str) -> Vec<Inline> {
    let scan = ScanIndex::new(text);
    let steps = Cell::new(text.len().saturating_mul(32).saturating_add(4096));
    let ctx = Ctx {
        scan: &scan,
        steps: &steps,
    };
    parse_range(text, 0, None, Marks::default(), &ctx).0
}

fn parse_range(
    text: &str,
    mut index: usize,
    closing: Option<&str>,
    marks: Marks,
    ctx: &Ctx<'_>,
) -> (Vec<Inline>, usize, bool) {
    let mut output = Vec::new();
    let mut after_image = false;
    while index < text.len() {
        spend_step(ctx.steps);
        if let Some(marker) = closing
            && text[index..].starts_with(marker)
        {
            return (output, index + marker.len(), true);
        }
        if let Some(next) = parse_escape(text, index, &mut output, marks) {
            after_image = false;
            index = next;
            continue;
        }
        if let Some(next) = parse_image_or_link(text, index, marks, &mut output, ctx) {
            after_image = text[index..].starts_with("![");
            index = next;
            continue;
        }
        if let Some(next) = parse_code_inline(text, index, &mut output, ctx.scan) {
            after_image = false;
            index = next;
            continue;
        }
        if let Some((next, inner)) = parse_marked(text, index, marks, ctx) {
            after_image = false;
            output.extend(inner);
            index = next;
            continue;
        }
        let character = text[index..].chars().next();
        if let Some(character) = character {
            let next = index + character.len_utf8();
            append_range_text(&mut output, &text[index..next], marks, after_image);
            after_image = false;
            index = next;
        } else {
            break;
        }
    }
    (output, index, closing.is_none())
}

#[inline]
fn spend_step(steps: &Cell<usize>) {
    let remaining = steps.get();
    if remaining > 0 {
        steps.set(remaining - 1);
    }
}

fn parse_escape(text: &str, index: usize, output: &mut Vec<Inline>, marks: Marks) -> Option<usize> {
    if text.as_bytes()[index] != b'\\' {
        return None;
    }
    let next = index + 1;
    let character = text.get(next..)?.chars().next()?;
    if is_marker(character) {
        let end = next + character.len_utf8();
        append_text(output, &text[next..end], marks, None);
        Some(end)
    } else {
        append_text(output, "\\", marks, None);
        Some(next)
    }
}

fn parse_image_or_link(
    text: &str,
    index: usize,
    marks: Marks,
    output: &mut Vec<Inline>,
    ctx: &Ctx<'_>,
) -> Option<usize> {
    let image = text[index..].starts_with("![");
    let link = image || text[index..].starts_with('[');
    if !link {
        return None;
    }
    let label_start = index + usize::from(image) + 1;
    let label_end = ctx.scan.find_unescaped(label_start, ']')?;
    if text.get(label_end + 1..)?.chars().next()? != '(' {
        return None;
    }
    let url_start = label_end + 2;
    let url_end = ctx.scan.find_unescaped(url_start, ')')?;
    let url = &text[url_start..url_end];
    let label = &text[label_start..label_end];
    if image {
        append_new(output, label, marks, None);
    } else {
        let nested_scan = ScanIndex::new(label);
        let nested_ctx = Ctx {
            scan: &nested_scan,
            steps: ctx.steps,
        };
        let (mut inlines, _, _) = parse_range(label, 0, None, marks, &nested_ctx);
        for inline in &mut inlines {
            inline.link = Some(url.to_owned());
        }
        output.extend(inlines);
    }
    Some(url_end + 1)
}

fn parse_code_inline(
    text: &str,
    index: usize,
    output: &mut Vec<Inline>,
    scan: &ScanIndex,
) -> Option<usize> {
    if text.as_bytes()[index] != b'`' {
        return None;
    }
    let (next, content) = parse_code(text, index, scan)?;
    append(
        output,
        content,
        Marks {
            code: true,
            ..Marks::default()
        },
        None,
    );
    Some(next)
}

fn parse_marked(
    text: &str,
    index: usize,
    marks: Marks,
    ctx: &Ctx<'_>,
) -> Option<(usize, Vec<Inline>)> {
    let (marker, bold, italic) = opening_marker(text, index)?;
    if ctx.steps.get() == 0
        || marks.depth >= MAX_EMPHASIS_DEPTH
        || !ctx.scan.has_marker_after(marker, index + marker.len())
    {
        return None;
    }
    let inner_marks = Marks {
        bold: marks.bold || bold,
        italic: marks.italic || italic,
        code: false,
        depth: marks.depth + 1,
    };
    let (inner, next, matched) =
        parse_range(text, index + marker.len(), Some(marker), inner_marks, ctx);
    matched.then_some((next, inner))
}

fn parse_code<'a>(text: &'a str, index: usize, scan: &ScanIndex) -> Option<(usize, &'a str)> {
    let run = text[index..].chars().take_while(|c| *c == '`').count();
    let content_start = index + run;
    let content_end = scan.find_backtick(content_start, run)?;
    Some((content_end + run, &text[content_start..content_end]))
}

fn opening_marker(text: &str, index: usize) -> Option<(&'static str, bool, bool)> {
    let rest = &text[index..];
    if rest.starts_with("***") {
        Some(("***", true, true))
    } else if rest.starts_with("**") {
        Some(("**", true, false))
    } else if rest.starts_with("__") {
        Some(("__", true, false))
    } else if rest.starts_with('*') {
        Some(("*", false, true))
    } else if rest.starts_with('_') {
        Some(("_", false, true))
    } else {
        None
    }
}

fn append_text(output: &mut Vec<Inline>, text: &str, marks: Marks, link: Option<&str>) {
    append(output, text, marks, link);
}

fn append_range_text(output: &mut Vec<Inline>, text: &str, marks: Marks, separate: bool) {
    if separate {
        append_new(output, text, marks, None);
    } else {
        append_text(output, text, marks, None);
    }
}

fn append(output: &mut Vec<Inline>, text: &str, marks: Marks, link: Option<&str>) {
    if text.is_empty() {
        return;
    }
    let link = link.map(str::to_owned);
    if let Some(last) = output.last_mut()
        && last.bold == marks.bold
        && last.italic == marks.italic
        && last.code == marks.code
        && last.link == link
    {
        last.text.push_str(text);
        return;
    }
    append_new(output, text, marks, link.as_deref());
}

fn append_new(output: &mut Vec<Inline>, text: &str, marks: Marks, link: Option<&str>) {
    if text.is_empty() {
        return;
    }
    let link = link.map(str::to_owned);
    output.push(Inline {
        text: text.to_owned(),
        bold: marks.bold,
        italic: marks.italic,
        code: marks.code,
        link,
    });
}

fn is_marker(character: char) -> bool {
    matches!(character, '*' | '_' | '`' | '[' | ']' | '(' | ')' | '!')
}
