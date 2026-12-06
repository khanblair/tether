package app.tether.connectorplatform

import org.junit.Assert.assertEquals
import org.junit.Test

class FanOutAnnouncerTest {
    private class Recorder(
        private val name: String,
        private val log: MutableList<String>,
        private val failWith: Exception? = null,
    ) : ConnectorAnnouncer {
        override fun announceApproval(
            sessionTitle: String,
            tool: String,
            target: String,
            sessionId: String,
            toolCallId: String,
        ) = record("approval $sessionId/$toolCallId")

        override fun announceResult(
            sessionTitle: String,
            status: String,
            lastReply: String,
        ) = record("result $sessionTitle/$status")

        override fun answeredInApp(
            sessionId: String,
            toolCallId: String,
            approved: Boolean,
        ) = record("answered $sessionId/$toolCallId/$approved")

        override fun expireSessionApprovals(sessionId: String) = record("expire $sessionId")

        private fun record(call: String) {
            log += "$name $call"
            failWith?.let { throw it }
        }
    }

    @Test
    fun `every call reaches every connector in order`() {
        val log = mutableListOf<String>()
        val fan = FanOutAnnouncer({ listOf(Recorder("a", log), Recorder("b", log)) })

        fan.announceApproval("t", "write", "x", "s1", "c1")
        fan.announceResult("t", "done", "reply")
        fan.answeredInApp("s1", "c1", approved = true)
        fan.expireSessionApprovals("s1")

        assertEquals(
            listOf(
                "a approval s1/c1",
                "b approval s1/c1",
                "a result t/done",
                "b result t/done",
                "a answered s1/c1/true",
                "b answered s1/c1/true",
                "a expire s1",
                "b expire s1",
            ),
            log,
        )
    }

    @Test
    fun `a connector that fails does not stop the others and the failure is reported`() {
        val log = mutableListOf<String>()
        val failures = mutableListOf<Exception>()
        val boom = IllegalStateException("boom")
        val fan =
            FanOutAnnouncer(
                { listOf(Recorder("a", log, failWith = boom), Recorder("b", log)) },
                onFailure = { failures += it },
            )

        fan.announceResult("t", "done", "reply")

        assertEquals(listOf("a result t/done", "b result t/done"), log)
        assertEquals(listOf<Exception>(boom), failures)
    }

    @Test
    fun `the targets are read at each call so a connector that starts later is included`() {
        val log = mutableListOf<String>()
        val targets = mutableListOf<ConnectorAnnouncer>(Recorder("a", log))
        val fan = FanOutAnnouncer({ targets.toList() })

        fan.expireSessionApprovals("s1")
        targets += Recorder("b", log)
        fan.expireSessionApprovals("s2")

        assertEquals(listOf("a expire s1", "a expire s2", "b expire s2"), log)
    }

    @Test
    fun `no running connector means nothing is sent and nothing fails`() {
        val failures = mutableListOf<Exception>()
        val fan = FanOutAnnouncer({ emptyList() }, onFailure = { failures += it })

        fan.announceResult("t", "done", "reply")

        assertEquals(0, failures.size)
    }
}
