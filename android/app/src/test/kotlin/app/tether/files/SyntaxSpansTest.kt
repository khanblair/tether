package app.tether.files

import androidx.compose.ui.graphics.Color
import app.tether.core.generated.HighlightKindView
import app.tether.core.generated.HighlightSpanView
import app.tether.design.tokens.TetherSyntaxColors
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SyntaxSpansTest {
    private val colors =
        TetherSyntaxColors(
            keyword = Color(1),
            string = Color(2),
            number = Color(3),
            comment = Color(4),
            function = Color(5),
            type = Color(6),
            variable = Color(7),
            punctuation = Color(8),
        )

    private fun span(
        start: Int,
        end: Int,
        kind: HighlightKindView = HighlightKindView.KEYWORD,
    ) = HighlightSpanView(start.toUInt(), end.toUInt(), kind)

    @Test
    fun spans_map_to_utf16_ranges_in_order() {
        val ranges = coloredRanges("val x", listOf(span(0, 3), span(4, 5, HighlightKindView.TYPE)))

        assertEquals(
            listOf(
                ColoredRange(0, 3, HighlightKindView.KEYWORD),
                ColoredRange(4, 5, HighlightKindView.TYPE),
            ),
            ranges,
        )
    }

    @Test
    fun columns_count_characters_so_a_multi_byte_character_is_one_column() {
        // "é" is one character but two UTF-8 bytes. "😀" is one code point but two UTF-16 units.
        val line = "é😀 x"
        val ranges = coloredRanges(line, listOf(span(3, 4)))

        assertEquals(listOf(ColoredRange(4, 5, HighlightKindView.KEYWORD)), ranges)
        assertEquals("x", line.substring(ranges.single().start, ranges.single().end))
    }

    @Test
    fun empty_spans_and_spans_past_the_line_are_ignored() {
        val ranges = coloredRanges("abc", listOf(span(2, 2), span(1, 9), span(5, 6)))

        assertTrue(ranges.isEmpty())
    }

    @Test
    fun an_overlapping_span_is_skipped() {
        val ranges = coloredRanges("abcdef", listOf(span(0, 4), span(2, 5), span(4, 6)))

        assertEquals(
            listOf(
                ColoredRange(0, 4, HighlightKindView.KEYWORD),
                ColoredRange(4, 6, HighlightKindView.KEYWORD),
            ),
            ranges,
        )
    }

    @Test
    fun annotated_text_keeps_every_character_and_styles_only_the_ranges() {
        val spans = listOf(span(0, 3), span(8, 9, HighlightKindView.NUMBER))
        val annotated = syntaxAnnotatedString("let x = 1", spans, colors)

        assertEquals("let x = 1", annotated.text)
        assertEquals(2, annotated.spanStyles.size)
        assertEquals(0, annotated.spanStyles[0].start)
        assertEquals(3, annotated.spanStyles[0].end)
        assertEquals(Color(3), annotated.spanStyles[1].item.color)
    }

    @Test
    fun a_constant_uses_the_number_color_and_the_accent_is_never_used() {
        assertEquals(colors.number, syntaxColorOf(HighlightKindView.CONSTANT, colors))
    }

    @Test
    fun a_file_over_either_limit_is_too_large() {
        assertFalse(isTooLargeForSyntax("a\n".repeat(SYNTAX_MAX_LINES - 1)))
        assertTrue(isTooLargeForSyntax("a\n".repeat(SYNTAX_MAX_LINES + 1)))
        assertTrue(isTooLargeForSyntax("a".repeat(SYNTAX_MAX_CHARS + 1)))
    }
}
