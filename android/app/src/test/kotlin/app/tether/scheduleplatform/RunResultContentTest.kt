package app.tether.scheduleplatform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RunResultContentTest {
    @Test
    fun theTaskNameIsTheTitleAndTheOutcomeIsTheSubText() {
        val content =
            runResultContent(
                taskTitle = "Daily summary",
                outcome = "Scheduled task finished",
                reply = "Summarised **12** issues.\n- 3 need review",
                reason = null,
            )
        assertEquals("Daily summary", content.title)
        assertEquals("Scheduled task finished", content.subText)
        assertEquals("Summarised 12 issues. 3 need review", content.collapsed)
        assertEquals("Summarised 12 issues.\n• 3 need review", content.expanded)
    }

    @Test
    fun aRunThatDidNotFinishShowsItsReason() {
        val content =
            runResultContent(
                "Backup",
                "Scheduled task needs attention",
                "",
                "The project folder is missing.",
            )
        assertEquals("The project folder is missing.", content.collapsed)
    }

    @Test
    fun withoutATaskNameTheOutcomeIsTheTitleAndWithoutTextThereIsNoGlimpse() {
        val content = runResultContent(null, "Scheduled task needs attention", "", null)
        assertEquals("Scheduled task needs attention", content.title)
        assertNull(content.subText)
        assertNull(content.collapsed)
        assertNull(content.expanded)
    }
}
