package app.tether.artifacts.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The fixtures match `core/crates/tether-artifacts/src/deck_tests.rs`, so both readers agree. */
class DeckSplitTest {
    @Test
    fun a_separator_line_ends_a_slide() {
        assertEquals(
            listOf("# One\n\nbody", "# Two\n\nbody"),
            splitDeck("# One\n\nbody\n---\n# Two\n\nbody"),
        )
    }

    @Test
    fun a_separator_inside_a_fence_stays_in_the_slide() {
        assertEquals(
            listOf("# One\n```\n---\n```", "# Two"),
            splitDeck("# One\n```\n---\n```\n---\n# Two"),
        )
    }

    @Test
    fun an_empty_slide_is_dropped() {
        assertEquals(listOf("# One", "# Two"), splitDeck("# One\n---\n\n---\n# Two\n---\n"))
    }

    @Test
    fun an_indented_or_longer_dash_line_is_not_a_separator() {
        assertEquals(1, splitDeck("# One\n  ---\n----\nbody").size)
    }

    @Test
    fun trailing_spaces_after_the_dashes_still_end_a_slide() {
        assertEquals(2, splitDeck("# One\n---   \n# Two").size)
    }

    @Test
    fun text_with_no_content_makes_no_slide() {
        assertTrue(splitDeck("  \n---\n\n").isEmpty())
    }

    @Test
    fun a_title_with_one_paragraph_is_a_title_slide() {
        assertTrue(isTitleSlide("# Title\n\nSubtitle"))
        assertTrue(isTitleSlide("## Title"))
    }

    @Test
    fun more_than_a_title_and_one_paragraph_is_a_content_slide() {
        assertEquals(false, isTitleSlide("# Title\n\nOne\n\nTwo"))
        assertEquals(false, isTitleSlide("# Title\n\n- a\n- b"))
        assertEquals(false, isTitleSlide("# Title\n\n```\ncode\n```"))
    }

    @Test
    fun a_slide_without_a_title_heading_is_a_content_slide() {
        assertEquals(false, isTitleSlide("Just a paragraph"))
        assertEquals(false, isTitleSlide("### Small heading\n\ntext"))
    }

    @Test
    fun a_blank_line_splits_plain_text_into_paragraphs() {
        assertEquals(listOf("One", "Two"), paragraphsOf("One\n\nTwo"))
        assertEquals(listOf("Subtitle"), paragraphsOf("\nSubtitle"))
        assertTrue(paragraphsOf("\n").isEmpty())
    }
}
