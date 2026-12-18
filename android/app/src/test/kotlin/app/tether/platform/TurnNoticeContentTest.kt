package app.tether.platform

import org.junit.Assert.assertEquals
import org.junit.Test

class TurnNoticeContentTest {
    @Test
    fun aFinishedTurnShowsAGlimpseOfItsReply() {
        val content =
            turnNoticeContent(
                sessionTitle = "Fix login",
                untitled = "Tether session",
                text = "## Done\n\nFixed the **login** bug.\n- added a test\n- updated the docs",
                fallback = "Open the session.",
            )
        assertEquals("Fix login", content.title)
        assertEquals("Done Fixed the login bug. added a test updated the docs", content.collapsed)
        assertEquals(
            "Done\nFixed the login bug.\n• added a test\n• updated the docs",
            content.expanded,
        )
    }

    @Test
    fun aFailedTurnShowsItsError() {
        val content =
            turnNoticeContent("Fix login", "Tether session", "The provider did not answer.", "x")
        assertEquals("The provider did not answer.", content.collapsed)
    }

    @Test
    fun aBlankTitleAndAReplyWithNoProseUseTheFallbacks() {
        val content =
            turnNoticeContent(" ", "Tether session", "```\nonly code\n```", "Open the session.")
        assertEquals("Tether session", content.title)
        assertEquals("Open the session.", content.collapsed)
        assertEquals("Open the session.", content.expanded)
    }
}
