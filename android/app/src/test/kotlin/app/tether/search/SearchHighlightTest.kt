package app.tether.search

import org.junit.Assert.assertEquals
import org.junit.Test

class SearchHighlightTest {
    @Test
    fun a_match_in_the_middle_of_the_text_is_marked() {
        assertEquals(listOf(4 until 8), highlightSpans("the battery", "batt"))
    }

    @Test
    fun the_match_ignores_letter_case() {
        assertEquals(listOf(0 until 4), highlightSpans("BATTERY", "batt"))
    }

    @Test
    fun every_occurrence_of_a_word_is_marked() {
        assertEquals(listOf(1 until 2, 3 until 4, 5 until 6), highlightSpans("banana", "a"))
    }

    @Test
    fun each_word_of_the_query_is_marked_on_its_own() {
        assertEquals(
            listOf(0 until 7, 8 until 12),
            highlightSpans("battery life", "battery life"),
        )
    }

    @Test
    fun no_match_marks_nothing() {
        assertEquals(emptyList<IntRange>(), highlightSpans("battery", "dark"))
    }

    @Test
    fun a_blank_query_marks_nothing() {
        assertEquals(emptyList<IntRange>(), highlightSpans("battery", "   "))
    }
}
