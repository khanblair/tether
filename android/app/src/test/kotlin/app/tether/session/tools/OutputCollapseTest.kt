package app.tether.session.tools

import org.junit.Assert.assertEquals
import org.junit.Test

class OutputCollapseTest {
    private fun lines(count: Int): String = (1..count).joinToString("\n") { "line $it" }

    @Test
    fun empty_output_has_no_lines_and_nothing_hidden() {
        val collapsed = collapseOutput("", expanded = false)

        assertEquals(CollapsedOutput("", totalLines = 0, hiddenLines = 0), collapsed)
    }

    @Test
    fun exactly_the_limit_shows_whole() {
        val collapsed = collapseOutput(lines(OUTPUT_COLLAPSE_LINES), expanded = false)

        assertEquals(OUTPUT_COLLAPSE_LINES, collapsed.totalLines)
        assertEquals(0, collapsed.hiddenLines)
    }

    @Test
    fun one_line_over_the_limit_hides_one() {
        val collapsed = collapseOutput(lines(OUTPUT_COLLAPSE_LINES + 1), expanded = false)

        assertEquals(OUTPUT_COLLAPSE_LINES, collapsed.text.lines().size)
        assertEquals(1, collapsed.hiddenLines)
        assertEquals(OUTPUT_COLLAPSE_LINES + 1, collapsed.totalLines)
    }

    @Test
    fun a_thousand_lines_show_the_first_twenty_four() {
        val collapsed = collapseOutput(lines(1000), expanded = false)

        assertEquals("line 1", collapsed.text.lines().first())
        assertEquals("line 24", collapsed.text.lines().last())
        assertEquals(OUTPUT_COLLAPSE_LINES, collapsed.text.lines().size)
        assertEquals(976, collapsed.hiddenLines)
    }

    @Test
    fun expanded_shows_every_line() {
        val collapsed = collapseOutput(lines(1000), expanded = true)

        assertEquals(1000, collapsed.text.lines().size)
        assertEquals(0, collapsed.hiddenLines)
    }

    @Test
    fun one_trailing_newline_is_not_an_extra_line() {
        val collapsed = collapseOutput("a\nb\n", expanded = false)

        assertEquals("a\nb", collapsed.text)
        assertEquals(2, collapsed.totalLines)
    }

    @Test
    fun crlf_line_ends_are_read_as_line_ends() {
        val collapsed = collapseOutput("a\r\nb\r\n", expanded = false)

        assertEquals("a\nb", collapsed.text)
        assertEquals(2, collapsed.totalLines)
    }

    @Test
    fun elided_marker_gives_its_blob_id() {
        val output = "preview\n[812 bytes elided, full output stored: blob-7]"

        assertEquals("blob-7", elidedBlobId(output))
        assertEquals(null, elidedBlobId("no marker here"))
    }
}
