package app.tether.search

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val LONG_RUN = 100
private const val NEEDLE_TEXT = " needle "
private const val SHORT_TEXT = "Battery saver is on"
private const val TRAILING_TEXT = "x"

class SearchTextTest {
    @Test
    fun query_terms_are_lowercase_words() {
        assertEquals(listOf("dark", "mode"), queryTerms("Dark  Mode"))
    }

    @Test
    fun query_terms_trim_and_drop_blank_words() {
        assertEquals(listOf("battery", "light"), queryTerms("  battery\t\n light "))
    }

    @Test
    fun blank_query_has_no_terms() {
        assertTrue(queryTerms("   ").isEmpty())
    }

    @Test
    fun all_words_match_in_any_order() {
        assertTrue(matchesQuery("mode dark", "Dark mode"))
    }

    @Test
    fun match_ignores_letter_case() {
        assertTrue(matchesQuery("DARK", "dark theme"))
    }

    @Test
    fun null_fields_are_skipped() {
        assertTrue(matchesQuery("dark", null, "dark mode", null))
        assertFalse(matchesQuery("light", null, "dark"))
    }

    @Test
    fun blank_query_matches_nothing() {
        assertFalse(matchesQuery("  ", "anything"))
    }

    @Test
    fun a_missing_word_fails_the_match() {
        assertFalse(matchesQuery("dark wifi", "Dark mode"))
    }

    @Test
    fun words_in_different_fields_both_match() {
        assertTrue(matchesQuery("battery saver", "Battery", "Saver"))
    }

    @Test
    fun no_fields_never_match_a_word() {
        assertFalse(matchesQuery("dark"))
    }

    @Test
    fun snippet_of_a_short_text_has_no_ellipsis() {
        assertEquals(SHORT_TEXT, snippetAround(SHORT_TEXT, "saver"))
    }

    @Test
    fun snippet_cuts_both_sides_with_ellipsis() {
        val text = "a".repeat(LONG_RUN) + NEEDLE_TEXT + "b".repeat(LONG_RUN)
        val snippet = snippetAround(text, "needle")!!
        assertTrue(snippet.startsWith("..."))
        assertTrue(snippet.endsWith("..."))
        assertTrue(snippet.contains("needle"))
        assertTrue(snippet.length < text.length)
    }

    @Test
    fun snippet_flattens_line_breaks() {
        val text = "first line\nsecond needle\n\nthird"
        assertEquals("first line second needle third", snippetAround(text, "needle"))
    }

    @Test
    fun snippet_is_null_without_a_match() {
        assertNull(snippetAround("Battery", "wifi"))
    }

    @Test
    fun snippet_is_null_for_blank_or_missing_text() {
        assertNull(snippetAround("   ", "battery"))
        assertNull(snippetAround(null, "battery"))
    }

    @Test
    fun match_near_the_start_has_no_leading_ellipsis() {
        val text = "Battery saver " + TRAILING_TEXT.repeat(LONG_RUN)
        val snippet = snippetAround(text, "battery")!!
        assertFalse(snippet.startsWith("..."))
        assertTrue(snippet.endsWith("..."))
    }

    @Test
    fun snippet_match_ignores_letter_case() {
        assertTrue(snippetAround("Dark MODE", "mode")!!.contains("MODE"))
    }

    @Test
    fun snippet_survives_text_whose_lowercase_is_longer() {
        // Current code throws StringIndexOutOfBoundsException here (substring(61, 58)).
        val text = "İ".repeat(LONG_RUN / 2) + " battery"
        assertTrue(snippetAround(text, "battery")!!.contains("battery"))
    }

    @Test
    fun several_terms_give_separate_ranges() {
        val text = "Dark mode and light mode"
        assertEquals(
            listOf(5..8, 14..18, 20..23),
            matchRanges(text, "mode light"),
        )
    }

    @Test
    fun touching_ranges_merge() {
        assertEquals(listOf(0..6), matchRanges("battery", "bat tery"))
    }

    @Test
    fun overlapping_ranges_merge() {
        assertEquals(listOf(0..6), matchRanges("battery", "bat battery"))
    }

    @Test
    fun repeated_matches_stay_separate() {
        assertEquals(listOf(0..2, 4..6), matchRanges("bar bar", "bar"))
    }

    @Test
    fun match_ranges_ignore_letter_case() {
        assertEquals(listOf(0..6, 8..14), matchRanges("Battery BATTERY", "battery"))
    }

    @Test
    fun no_match_gives_no_ranges() {
        assertTrue(matchRanges("Battery", "wifi").isEmpty())
        assertTrue(matchRanges("Battery", "  ").isEmpty())
    }

    @Test
    fun match_ranges_stay_inside_text_whose_lowercase_is_longer() {
        // Expected 2..8. The current code returns 3..9, which is past the end of "İ battery".
        assertEquals(listOf(2..8), matchRanges("İ battery", "battery"))
    }
}
