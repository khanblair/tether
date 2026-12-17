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
}

/// Parses the supported inline Markdown without returning an error.
#[must_use]
pub fn parse_inlines(text: &str) -> Vec<Inline> {
    parse_range(text, 0, None, Marks::default()).0
}

fn parse_range(
    text: &str,
    mut index: usize,
    closing: Option<&str>,
    marks: Marks,
) -> (Vec<Inline>, usize, bool) {
    let mut output = Vec::new();
    while index < text.len() {
        if let Some(marker) = closing
            && text[index..].starts_with(marker)
        {
            return (output, index + marker.len(), true);
        }
        if let Some(next) = parse_escape(text, index, &mut output, marks) {
            index = next;
            continue;
        }
        if let Some(next) = parse_image_or_link(text, index, marks, &mut output) {
            index = next;
            continue;
        }
        if let Some(next) = parse_code_inline(text, index, &mut output) {
            index = next;
            continue;
        }
        if let Some((next, inner)) = parse_marked(text, index, marks) {
            output.extend(inner);
            index = next;
            continue;
        }
        let character = text[index..].chars().next();
        if let Some(character) = character {
            let next = index + character.len_utf8();
            append_text(&mut output, &text[index..next], marks, None);
            index = next;
        } else {
            break;
        }
    }
    (output, index, closing.is_none())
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
) -> Option<usize> {
    let image = text[index..].starts_with("![");
    let link = image || text[index..].starts_with('[');
    if !link {
        return None;
    }
    let label_start = index + usize::from(image) + 1;
    let label_end = find_unescaped_char(text, label_start, ']')?;
    if text.get(label_end + 1..)?.chars().next()? != '(' {
        return None;
    }
    let url_start = label_end + 2;
    let url_end = find_unescaped_char(text, url_start, ')')?;
    let url = &text[url_start..url_end];
    let label = &text[label_start..label_end];
    if image {
        append_text(output, label, marks, None);
    } else {
        let (mut inlines, _, _) = parse_range(label, 0, None, marks);
        for inline in &mut inlines {
            inline.link = Some(url.to_owned());
        }
        output.extend(inlines);
    }
    Some(url_end + 1)
}

fn parse_code_inline(text: &str, index: usize, output: &mut Vec<Inline>) -> Option<usize> {
    if text.as_bytes()[index] != b'`' {
        return None;
    }
    let (next, content) = parse_code(text, index)?;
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

fn parse_marked(text: &str, index: usize, marks: Marks) -> Option<(usize, Vec<Inline>)> {
    let (marker, bold, italic) = opening_marker(text, index)?;
    let inner_marks = Marks {
        bold: marks.bold || bold,
        italic: marks.italic || italic,
        code: false,
    };
    let (inner, next, matched) = parse_range(text, index + marker.len(), Some(marker), inner_marks);
    matched.then_some((next, inner))
}

fn parse_code(text: &str, index: usize) -> Option<(usize, &str)> {
    let run = text[index..].chars().take_while(|c| *c == '`').count();
    let marker = &text[index..index + run];
    let content_start = index + run;
    let content_end = text[content_start..].find(marker)? + content_start;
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

fn find_unescaped_char(text: &str, start: usize, target: char) -> Option<usize> {
    let mut index = start;
    while index < text.len() {
        let character = text[index..].chars().next()?;
        if character == target {
            return Some(index);
        }
        index += character.len_utf8();
        if character == '\\'
            && index < text.len()
            && let Some(escaped) = text[index..].chars().next()
        {
            index += escaped.len_utf8();
        }
    }
    None
}

fn append_text(output: &mut Vec<Inline>, text: &str, marks: Marks, link: Option<&str>) {
    append(output, text, marks, link);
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
