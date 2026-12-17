use crate::md_inline::{Inline, parse_inlines};

/// One supported Markdown block.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Block {
    /// A heading from level 1 through 6.
    Heading {
        /// Heading depth.
        level: u8,
        /// Heading text.
        inlines: Vec<Inline>,
    },
    /// A paragraph of inline text.
    Paragraph(Vec<Inline>),
    /// A bullet list item. Levels are capped at 2.
    Bullet {
        /// List nesting level.
        level: u8,
        /// Item text.
        inlines: Vec<Inline>,
    },
    /// A numbered list item. Levels are capped at 2.
    Numbered {
        /// List nesting level.
        level: u8,
        /// Number shown for this item.
        number: u32,
        /// Item text.
        inlines: Vec<Inline>,
    },
    /// A block quote.
    Quote(Vec<Inline>),
    /// A fenced code block.
    Code {
        /// Optional language tag.
        language: Option<String>,
        /// Code body.
        text: String,
    },
    /// A pipe table with a header and body rows.
    Table {
        /// Header cells.
        header: Vec<Vec<Inline>>,
        /// Body rows.
        rows: Vec<Vec<Vec<Inline>>>,
    },
    /// A horizontal rule.
    Rule,
}

/// Parses the supported block Markdown without returning an error.
#[must_use]
pub fn parse_blocks(markdown: &str) -> Vec<Block> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut blocks = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim().is_empty() {
            index += 1;
        } else if let Some((block, next)) = parse_fence(&lines, index) {
            blocks.push(block);
            index = next;
        } else if let Some((level, text)) = heading(lines[index]) {
            blocks.push(Block::Heading {
                level,
                inlines: parse_inlines(text),
            });
            index += 1;
        } else if let Some((block, next)) = parse_table(&lines, index) {
            blocks.push(block);
            index = next;
        } else if let Some(item) = list_item(lines[index]) {
            let (block, next) = parse_list_item(&lines, index, &item);
            blocks.push(block);
            index = next;
        } else if let Some(text) = quote_line(lines[index]) {
            let (text, next) = parse_quote(&lines, index, text);
            blocks.push(Block::Quote(parse_inlines(&text)));
            index = next;
        } else if is_rule(lines[index]) {
            blocks.push(Block::Rule);
            index += 1;
        } else {
            let (text, next) = parse_paragraph(&lines, index);
            blocks.push(Block::Paragraph(parse_inlines(&text)));
            index = next;
        }
    }
    blocks
}

fn parse_fence(lines: &[&str], start: usize) -> Option<(Block, usize)> {
    let (character, length, language) = fence_start(lines[start])?;
    let mut code = Vec::new();
    let mut index = start + 1;
    while index < lines.len() && !is_fence_close(lines[index], character, length) {
        code.push(lines[index]);
        index += 1;
    }
    if index < lines.len() {
        index += 1;
    }
    Some((
        Block::Code {
            language: (!language.is_empty()).then(|| language.to_owned()),
            text: code.join("\n"),
        },
        index,
    ))
}

fn parse_table(lines: &[&str], start: usize) -> Option<(Block, usize)> {
    let header = table_cells(lines[start])?;
    let separator = table_cells(lines.get(start + 1).copied()?)?;
    if header.is_empty() || !valid_separator(&separator, header.len()) {
        return None;
    }
    let mut rows = Vec::new();
    let mut index = start + 2;
    while let Some(line) = lines.get(index).copied() {
        let Some(cells) = table_cells(line) else {
            break;
        };
        if cells.is_empty() || valid_separator(&cells, header.len()) {
            break;
        }
        rows.push(cells.into_iter().map(|cell| parse_inlines(&cell)).collect());
        index += 1;
    }
    Some((
        Block::Table {
            header: header
                .into_iter()
                .map(|cell| parse_inlines(&cell))
                .collect(),
            rows,
        },
        index,
    ))
}

fn parse_list_item(lines: &[&str], start: usize, item: &ListItem<'_>) -> (Block, usize) {
    let mut text = item.text.to_owned();
    let mut index = start + 1;
    while let Some(line) = lines.get(index).copied() {
        if line.trim().is_empty() || list_item(line).is_some() {
            break;
        }
        if leading_spaces(line) < 2 {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line.trim());
        index += 1;
    }
    let inlines = parse_inlines(&text);
    let block = if item.numbered {
        Block::Numbered {
            level: item.level,
            number: item.number,
            inlines,
        }
    } else {
        Block::Bullet {
            level: item.level,
            inlines,
        }
    };
    (block, index)
}

fn parse_quote(lines: &[&str], start: usize, first: &str) -> (String, usize) {
    let mut text = first.to_owned();
    let mut index = start + 1;
    while let Some(line) = lines.get(index).copied() {
        let Some(next) = quote_line(line) else {
            break;
        };
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(next);
        index += 1;
    }
    (text, index)
}

fn parse_paragraph(lines: &[&str], start: usize) -> (String, usize) {
    let mut text = lines[start].trim().to_owned();
    let mut index = start + 1;
    while let Some(line) = lines.get(index).copied() {
        if line.trim().is_empty() || is_block_start(lines, index) {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line.trim());
        index += 1;
    }
    (text, index)
}

fn is_block_start(lines: &[&str], index: usize) -> bool {
    heading(lines[index]).is_some()
        || fence_start(lines[index]).is_some()
        || list_item(lines[index]).is_some()
        || quote_line(lines[index]).is_some()
        || is_rule(lines[index])
        || parse_table(lines, index).is_some()
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&level) || line.as_bytes().get(level) != Some(&b' ') {
        return None;
    }
    Some((u8::try_from(level).ok()?, line[level + 1..].trim()))
}

struct ListItem<'a> {
    level: u8,
    numbered: bool,
    number: u32,
    text: &'a str,
}

fn list_item(line: &str) -> Option<ListItem<'_>> {
    let spaces = leading_spaces(line);
    let rest = &line[spaces..];
    let marker = rest.as_bytes().first().copied()?;
    if matches!(marker, b'-' | b'*' | b'+') {
        let after = rest.get(1..)?;
        if after.chars().next()?.is_whitespace() {
            return Some(ListItem {
                level: u8::try_from((spaces / 2).min(2)).ok()?,
                numbered: false,
                number: 0,
                text: after.trim(),
            });
        }
    }
    let digit_end = rest
        .char_indices()
        .take_while(|(_, character)| character.is_ascii_digit())
        .map(|(index, character)| index + character.len_utf8())
        .last()?;
    let delimiter = rest[digit_end..].chars().next()?;
    if !matches!(delimiter, '.' | ')') {
        return None;
    }
    let after = &rest[digit_end + delimiter.len_utf8()..];
    if !after.chars().next()?.is_whitespace() {
        return None;
    }
    Some(ListItem {
        level: u8::try_from((spaces / 2).min(2)).ok()?,
        numbered: true,
        number: rest[..digit_end].parse().unwrap_or(u32::MAX),
        text: after.trim(),
    })
}

fn quote_line(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest).trim())
}

fn table_cells(line: &str) -> Option<Vec<String>> {
    if !line.contains('|') {
        return None;
    }
    let mut cells: Vec<String> = line.split('|').map(|cell| cell.trim().to_owned()).collect();
    if line.trim_start().starts_with('|') {
        cells.remove(0);
    }
    if line.trim_end().ends_with('|') {
        cells.pop();
    }
    Some(cells)
}

fn valid_separator(cells: &[String], expected: usize) -> bool {
    cells.len() == expected
        && cells.iter().all(|cell| {
            let trimmed = cell.trim();
            let body = trimmed
                .strip_prefix(':')
                .unwrap_or(trimmed)
                .strip_suffix(':')
                .unwrap_or_else(|| trimmed.strip_prefix(':').unwrap_or(trimmed));
            body.len() >= 3 && body.bytes().all(|byte| byte == b'-')
        })
}

fn fence_start(line: &str) -> Option<(char, usize, &str)> {
    let character = line.chars().next()?;
    if !matches!(character, '`' | '~') {
        return None;
    }
    let length = line.chars().take_while(|item| *item == character).count();
    if length < 3 {
        return None;
    }
    Some((character, length, line[length..].trim()))
}

fn is_fence_close(line: &str, character: char, length: usize) -> bool {
    let trimmed = line.trim_end();
    let count = trimmed
        .chars()
        .take_while(|item| *item == character)
        .count();
    count >= length && trimmed[count..].trim().is_empty()
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.chars().count() < 3 {
        return false;
    }
    let Some(character) = trimmed.chars().next() else {
        return false;
    };
    matches!(character, '-' | '*' | '_') && trimmed.chars().all(|item| item == character)
}

fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|byte| *byte == b' ').count()
}

#[cfg(test)]
#[path = "md_blocks_tests.rs"]
mod tests;
