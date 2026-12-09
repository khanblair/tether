package app.tether.home

import app.tether.design.components.SessionState
import app.tether.updates.UpdatesUiState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FailureDismissalsTest {
    private class MemoryDismissals : FailureDismissals {
        val kept = mutableSetOf<String>()

        override fun isDismissed(
            sessionId: String,
            updatedAt: Long,
        ) = "$sessionId:$updatedAt" in kept

        override fun dismiss(
            sessionId: String,
            updatedAt: Long,
        ) {
            kept += "$sessionId:$updatedAt"
        }
    }

    private class FixedSource(
        var list: List<SessionSummary>,
    ) : SessionsSource {
        override fun sessions() = list

        override fun archivedSessions() = emptyList<SessionSummary>()
    }

    private val noUpdate = UpdatesUiState(currentVersion = "0.0.3", installsInApp = true)

    private fun session(
        id: String,
        state: SessionState,
        updatedAt: Long,
    ) = SessionSummary(id, "title $id", "Chat", state, updatedAt)

    @Test
    fun aDismissedFailureLeavesTheAttentionList() {
        val dismissals = MemoryDismissals()
        val source =
            DismissingSessionsSource(
                FixedSource(listOf(session("a", SessionState.Failed, 10L))),
                dismissals,
            )
        assertEquals(1, attentionItems(source.sessions(), noUpdate).size)

        dismissals.dismiss("a", 10L)

        assertTrue(attentionItems(source.sessions(), noUpdate).isEmpty())
        assertEquals(SessionState.Idle, source.sessions().single().state)
    }

    @Test
    fun aFailureThatHappensAgainReturns() {
        val dismissals = MemoryDismissals().apply { dismiss("a", 10L) }
        val inner = FixedSource(listOf(session("a", SessionState.Failed, 10L)))
        val source = DismissingSessionsSource(inner, dismissals)
        assertTrue(attentionItems(source.sessions(), noUpdate).isEmpty())

        inner.list = listOf(session("a", SessionState.Failed, 99L))

        assertEquals(1, attentionItems(source.sessions(), noUpdate).size)
    }

    @Test
    fun dismissingOneFailureLeavesTheOthersAndOtherStates() {
        val dismissals = MemoryDismissals().apply { dismiss("a", 10L) }
        val source =
            DismissingSessionsSource(
                FixedSource(
                    listOf(
                        session("a", SessionState.Failed, 10L),
                        session("b", SessionState.Failed, 11L),
                        session("c", SessionState.Waiting, 12L),
                        session("d", SessionState.Running, 10L),
                    ),
                ),
                dismissals,
            )

        val byId = source.sessions().associateBy { it.id }

        assertEquals(SessionState.Idle, byId.getValue("a").state)
        assertEquals(SessionState.Failed, byId.getValue("b").state)
        assertEquals(SessionState.Waiting, byId.getValue("c").state)
        assertEquals(SessionState.Running, byId.getValue("d").state)
        assertFalse(dismissals.isDismissed("b", 11L))
    }
}
