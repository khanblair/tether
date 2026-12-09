package app.tether.session.agent

import app.tether.session.tools.CallRow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SettledCallsTest {
    private fun call(
        id: String,
        target: String = "",
        durationMs: Long? = null,
        exitCode: Int? = null,
    ) = ToolCallUi(
        id = id,
        tool = "run_command",
        target = target,
        status = ToolStatus.Succeeded,
        output = "",
        outputTruncated = false,
        exitCode = exitCode,
        durationMs = durationMs,
    )

    private val saved = mapOf("a" to call("a"), "b" to call("b"))

    @Test
    fun nothingSettlesWhileTheTurnRunsOrAnApprovalWaits() {
        assertTrue(settledCalls(listOf(call("a")), saved, turnOpen = true).isEmpty())
    }

    @Test
    fun aFinishedTurnSettlesTheCallsTheTranscriptSaved() {
        val live = listOf(call("a"), call("c"))

        assertEquals(setOf("a"), settledCalls(live, saved, turnOpen = false).keys)
    }

    @Test
    fun aSettledCallKeepsItsLiveTargetExitCodeAndDuration() {
        val live = listOf(call("a", target = "npm run dev", durationMs = 8_600L, exitCode = 0))

        val settled = settledCalls(live, saved, turnOpen = false).getValue("a")

        assertEquals("npm run dev", settled.target)
        assertEquals(8_600L, settled.durationMs)
        assertEquals(0, settled.exitCode)
    }

    @Test
    fun aSettledCallKeepsTheSavedTargetWhenTheLiveOneIsBlank() {
        val stored = mapOf("a" to call("a", target = "src/main.js"))

        val settled = settledCalls(listOf(call("a")), stored, turnOpen = false).getValue("a")

        assertEquals("src/main.js", settled.target)
    }

    @Test
    fun theLiveSectionLeavesSettledCallsOut() {
        val items = liveItems(listOf(call("a"), call("c")), emptyList(), null, null, setOf("a"))

        val shown = items.filterIsInstance<LiveItem.Tools>().map { it.row }

        assertEquals(1, shown.size)
        assertEquals("c", (shown.single() as CallRow.Single).call.id)
    }
}
