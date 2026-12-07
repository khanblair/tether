package app.tether.artifacts.viewer

import app.tether.artifacts.TextAuthor
import org.junit.Assert.assertEquals
import org.junit.Test

class ArtifactVersionsSheetTest {
    private val labels =
        mapOf(
            TextAuthor.Agent to "Agent",
            TextAuthor.You to "You",
            TextAuthor.Restore to "Restored",
        )

    @Test
    fun agentWithoutNoteShowsAuthorAndTime() {
        assertEquals(
            "Agent · 2 min ago",
            versionSubtitle(TextAuthor.Agent, null, "2 min ago", labels),
        )
    }

    @Test
    fun youWithBlankNoteOmitsNote() {
        assertEquals(
            "You · just now",
            versionSubtitle(TextAuthor.You, "   ", "just now", labels),
        )
    }

    @Test
    fun restoreWithNoteAddsTrimmedNote() {
        assertEquals(
            "Restored · 1 h ago · Back to the first draft",
            versionSubtitle(TextAuthor.Restore, "  Back to the first draft ", "1 h ago", labels),
        )
    }

    @Test
    fun youWithNoteAddsNote() {
        assertEquals(
            "You · 3 days ago · Fixed the totals",
            versionSubtitle(TextAuthor.You, "Fixed the totals", "3 days ago", labels),
        )
    }
}
