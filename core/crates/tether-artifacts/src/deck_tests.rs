use super::*;

fn title_text(slide: &DeckSlide) -> Option<String> {
    slide
        .title
        .as_ref()
        .map(|inlines| inlines.iter().map(|inline| inline.text.as_str()).collect())
}

#[test]
fn splits_slides_on_separator_lines() {
    let actual = parse_deck("# One\n\nbody\n---\n# Two\n\nbody").expect("deck");

    assert_eq!(actual.len(), 2);
    assert_eq!(title_text(&actual[0]).as_deref(), Some("One"));
    assert_eq!(title_text(&actual[1]).as_deref(), Some("Two"));
}

#[test]
fn an_indented_or_longer_dash_line_is_not_a_separator() {
    let actual = parse_deck("# One\n  ---\n----\nbody").expect("deck");

    assert_eq!(actual.len(), 1);
}

#[test]
fn trailing_spaces_after_the_dashes_still_end_a_slide() {
    let actual = parse_deck("# One\n---  \n# Two").expect("deck");

    assert_eq!(actual.len(), 2);
}

#[test]
fn keeps_separator_inside_a_fence() {
    let actual = parse_deck("# One\n```\n---\n```\n---\n# Two").expect("deck");

    assert_eq!(actual.len(), 2);
    assert_eq!(actual[0].blocks.len(), 1);
}

#[test]
fn accepts_title_from_level_one_and_level_two_headings() {
    let actual = parse_deck("# One\n---\n## Two").expect("deck");

    assert_eq!(title_text(&actual[0]).as_deref(), Some("One"));
    assert_eq!(title_text(&actual[1]).as_deref(), Some("Two"));
}

#[test]
fn keeps_a_later_heading_as_a_block() {
    let actual = parse_deck("# Title\n\n## Later").expect("deck");

    assert!(matches!(
        actual[0].blocks[0],
        Block::Heading { level: 2, .. }
    ));
}

#[test]
fn chooses_title_layout_for_a_title_and_one_paragraph() {
    let actual = parse_deck("# Title\n\nSubtitle").expect("deck");

    assert_eq!(actual[0].layout, SlideLayout::Title);
}

#[test]
fn chooses_content_layout_for_more_than_a_title_and_paragraph() {
    let actual = parse_deck("# Title\n\nOne\n\nTwo").expect("deck");

    assert_eq!(actual[0].layout, SlideLayout::Content);
}

#[test]
fn drops_empty_slides() {
    let actual = parse_deck("---\n\n# Kept\n---\n   \n---").expect("deck");

    assert_eq!(actual.len(), 1);
}

#[test]
fn refuses_a_deck_with_no_slides() {
    let error = parse_deck("---\n---").expect_err("empty deck");

    assert_eq!(
        error.to_string(),
        "invalid artifact: A deck needs at least one slide."
    );
}

#[test]
fn refuses_more_than_one_hundred_slides() {
    let deck = (0..101)
        .map(|_| "slide")
        .collect::<Vec<_>>()
        .join("\n---\n");
    let error = parse_deck(&deck).expect_err("too many slides");

    assert_eq!(
        error.to_string(),
        "invalid artifact: A deck has at most 100 slides."
    );
}

#[test]
fn accepts_one_hundred_slides() {
    let deck = (0..100)
        .map(|_| "slide")
        .collect::<Vec<_>>()
        .join("\n---\n");

    assert_eq!(parse_deck(&deck).expect("deck").len(), 100);
}

#[test]
fn accepts_a_slide_without_a_title() {
    let actual = parse_deck("paragraph only").expect("deck");

    assert_eq!(title_text(&actual[0]), None);
    assert_eq!(actual[0].layout, SlideLayout::Content);
}
