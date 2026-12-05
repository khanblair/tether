package app.tether.session.agent

import app.tether.core.generated.CiJobView
import app.tether.core.generated.CoreEventView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CiRunProgressStateTest {
    @Test
    fun progress_event_reaches_the_agent_state_and_clears_on_new_turn() {
        val event =
            CoreEventView.CiRunProgress(
                "s1",
                "call-1",
                42uL,
                "in_progress",
                null,
                72_000uL,
                3u,
                listOf(CiJobView("Build", "completed", "success")),
            )
        val state = AgentLoopState().onEvent(event)

        assertEquals(
            CiRunProgressUi(
                runId = 42uL,
                status = "in_progress",
                conclusion = null,
                elapsedMs = 72_000uL,
                attempt = 3u,
                jobs = listOf(CiJobUi("Build", "completed", "success")),
                toolCallId = "call-1",
            ),
            state.ciProgress,
        )
        assertNull(state.onNewTurn().ciProgress)
    }
}
