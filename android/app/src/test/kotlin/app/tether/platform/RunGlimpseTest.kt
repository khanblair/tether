package app.tether.platform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RunGlimpseTest {
    @Test
    fun theLineHasNoMarkdownMarks() {
        val reply =
            "## Done\n\nI fixed **three** bugs in `parse.rs` and read [the notes](https://x.dev/n)."
        assertEquals("Done I fixed three bugs in parse.rs and read the notes.", glimpseLine(reply))
    }

    @Test
    fun aLongReplyEndsAtAWordWithAnEllipsis() {
        val reply = "word ".repeat(100)
        val line = glimpseLine(reply)
        assertTrue(line.length <= GLIMPSE_LINE_MAX)
        assertTrue(line.endsWith("word…"))
    }

    @Test
    fun aShortReplyIsNotCut() {
        assertEquals("All tests pass.", glimpseLine("All tests pass."))
    }

    @Test
    fun codeBlocksAndTableRulesAreLeftOut() {
        val reply = "Changed the parser.\n```rust\nlet x = 1;\n```\n| a | b |\n|---|---|\nDone."
        assertEquals("Changed the parser. | a | b | Done.", glimpseLine(reply))
    }

    @Test
    fun theExpandedTextKeepsBulletsAndLines() {
        val reply = "Summary:\n- fixed the login\n- added a test\n* wrote the docs"
        assertEquals(
            "Summary:\n• fixed the login\n• added a test\n• wrote the docs",
            glimpseText(reply),
        )
    }

    @Test
    fun theExpandedTextHoldsAtMostSixLinesAndTheCharacterLimit() {
        val reply = (1..20).joinToString("\n") { "line $it" }
        assertEquals(6, glimpseText(reply).lines().size)
        assertTrue(glimpseText("word ".repeat(400)).length <= GLIMPSE_TEXT_MAX)
    }

    @Test
    fun snakeCaseAndStarsInsideWordsStayAsTheyAre() {
        assertEquals("Renamed my_var and 2*3 to ok.", glimpseLine("Renamed my_var and 2*3 to ok."))
    }

    @Test
    fun aReplyWithNoProseGivesNothing() {
        assertEquals("", glimpseLine(""))
        assertEquals("", glimpseLine("```\ncode only\n```"))
        assertEquals("", glimpseText("   \n\n"))
    }

    @Test
    fun aNoticeShowsNoResultTextWhenTheGlimpseIsOff() {
        assertEquals(
            "",
            noticeResultText(enabled = false, ok = true, reply = "Done", message = "m"),
        )
        assertEquals(
            "",
            noticeResultText(enabled = false, ok = false, reply = "Done", message = "m"),
        )
    }

    @Test
    fun aNoticeShowsTheReplyWhenATurnWorkedAndTheMessageWhenItFailed() {
        assertEquals(
            "Done",
            noticeResultText(enabled = true, ok = true, reply = "Done", message = "m"),
        )
        assertEquals(
            "m",
            noticeResultText(enabled = true, ok = false, reply = "Done", message = "m"),
        )
    }
}
