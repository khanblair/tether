use crate::ArtifactError;
use crate::md_blocks::{Block, parse_blocks};
use crate::md_inline::Inline;

/// The parsed content and layout of one deck slide.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeckSlide {
    /// The first level-one or level-two heading, when present.
    pub title: Option<Vec<Inline>>,
    /// Blocks other than the slide title.
    pub blocks: Vec<Block>,
    /// The layout selected from the slide's content.
    pub layout: SlideLayout,
}

/// The two layouts supported by the slide reader.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlideLayout {
    /// A title and optional subtitle paragraph.
    Title,
    /// A slide with general content.
    Content,
}

/// Splits a Markdown deck into parsed slides.
///
/// # Errors
/// Returns an error when no non-empty slide remains or the deck has more than 100 slides.
pub fn parse_deck(markdown: &str) -> Result<Vec<DeckSlide>, ArtifactError> {
    let mut slides = Vec::new();
    let mut current = Vec::new();
    let mut fence = None;
    for line in markdown.lines() {
        if consume_fenced_line(line, &mut fence, &mut current) {
            continue;
        }
        if let Some((character, length)) = fence_start(line) {
            current.push(line);
            fence = Some((character, length));
        } else if is_slide_separator(line) {
            add_slide(&mut slides, &current);
            current.clear();
        } else {
            current.push(line);
        }
    }
    add_slide(&mut slides, &current);
    if slides.is_empty() {
        return Err(ArtifactError::Invalid(
            "A deck needs at least one slide.".into(),
        ));
    }
    if slides.len() > 100 {
        return Err(ArtifactError::Invalid(
            "A deck has at most 100 slides.".into(),
        ));
    }
    Ok(slides)
}

fn consume_fenced_line<'a>(
    line: &'a str,
    fence: &mut Option<(char, usize)>,
    current: &mut Vec<&'a str>,
) -> bool {
    let Some((character, length)) = *fence else {
        return false;
    };
    current.push(line);
    if is_fence_close(line, character, length) {
        *fence = None;
    }
    true
}

fn add_slide(slides: &mut Vec<DeckSlide>, lines: &[&str]) {
    let blocks = parse_blocks(&lines.join("\n"));
    let mut title = None;
    let mut remaining = blocks;
    if let Some(index) = remaining
        .iter()
        .position(|block| matches!(block, Block::Heading { level, .. } if *level <= 2))
        && let Block::Heading { inlines, .. } = remaining.remove(index)
    {
        title = Some(inlines);
    }
    if title.is_none() && remaining.is_empty() {
        return;
    }
    let layout = if title.is_some()
        && (remaining.is_empty()
            || (remaining.len() == 1 && matches!(remaining[0], Block::Paragraph(_))))
    {
        SlideLayout::Title
    } else {
        SlideLayout::Content
    };
    slides.push(DeckSlide {
        title,
        blocks: remaining,
        layout,
    });
}

fn is_slide_separator(line: &str) -> bool {
    !line.starts_with(char::is_whitespace) && line.trim_end() == "---"
}

fn fence_start(line: &str) -> Option<(char, usize)> {
    let character = line.chars().next()?;
    if !matches!(character, '`' | '~') {
        return None;
    }
    let length = line.chars().take_while(|item| *item == character).count();
    (length >= 3).then_some((character, length))
}

fn is_fence_close(line: &str, character: char, length: usize) -> bool {
    let trimmed = line.trim_end();
    let count = trimmed
        .chars()
        .take_while(|item| *item == character)
        .count();
    count >= length && trimmed[count..].trim().is_empty()
}

#[cfg(test)]
#[path = "deck_tests.rs"]
mod tests;
