package app.tether.session.loads

import app.tether.core.generated.SessionStatusView
import app.tether.session.SessionInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

private fun loadsWith(title: String?) =
    SessionLoads(
        instructionsFile = null,
        instructionsLines = 0,
        memoryEntries = 0,
        skillsAvailable = 0,
        lastSessionTitle = title,
        lastSessionUpdatedAtMs = if (title == null) null else 1L,
    )

private fun info(
    id: String,
    title: String,
    updatedAtMs: Long,
) = SessionInfo(id, title, SessionStatusView.IDLE, updatedAtMs)

class SessionLoadsDetailsTest {
    @Test
    fun detail_count_chooses_none_one_or_many() {
        assertEquals(DetailCount.None, detailCount(0))
        assertEquals(DetailCount.One, detailCount(1))
        assertEquals(DetailCount.Many, detailCount(2))
    }

    @Test
    fun instructions_detail_distinguishes_file_and_missing_file() {
        assertEquals(false, instructionsDetail(null))
        assertEquals(true, instructionsDetail("AGENTS.md"))
    }

    @Test
    fun last_session_skips_the_current_empty_session() {
        val sessions =
            listOf(info("new", "", 30L), info("old", "Fix login", 20L), info("older", "Docs", 10L))

        val result = loadsWith("").withLastSessionExcluding(sessions, excludedId = "new")

        assertEquals("Fix login", result.lastSessionTitle)
        assertEquals(20L, result.lastSessionUpdatedAtMs)
    }

    @Test
    fun last_session_is_null_when_the_current_session_is_the_only_one() {
        val result = loadsWith("").withLastSessionExcluding(listOf(info("new", "", 30L)), "new")

        assertNull(result.lastSessionTitle)
        assertNull(result.lastSessionUpdatedAtMs)
    }

    @Test
    fun last_session_skips_other_sessions_with_no_title() {
        val sessions =
            listOf(info("a", "", 30L), info("b", "Fix login", 20L), info("c", "", 10L))

        val result = loadsWith(null).withLastSessionExcluding(sessions, excludedId = "c")

        assertEquals("Fix login", result.lastSessionTitle)
    }
}
