package app.tether.session.servers

import app.tether.core.generated.ProcessStatusView
import app.tether.core.generated.ProcessView
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ServerProcessRegistryTest {
    private class FakeControl : SessionProcessControl {
        val stopped = mutableListOf<String>()

        override fun listProcesses(): List<ProcessView> = emptyList()

        override fun stopProcess(processId: String) {
            stopped += processId
        }
    }

    @After
    fun clear() = ServerProcessRegistry.clearForTests()

    @Test
    fun stop_owned_stops_through_the_open_session_that_owns_the_process() {
        val control = FakeControl()
        val server = ProcessView("p1", "npm run dev", ProcessStatusView.Running, null, 0uL)
        ServerProcessRegistry.register("session-1", listOf(server))
        ServerProcessRegistry.attach("session-1", control)

        assertTrue(ServerProcessRegistry.stopOwned("p1"))
        assertEquals(listOf("p1"), control.stopped)
    }

    @Test
    fun stop_owned_is_false_when_no_open_session_owns_the_process() {
        val control = FakeControl()
        ServerProcessRegistry.attach("session-1", control)

        assertFalse(ServerProcessRegistry.stopOwned("p1"))
        assertTrue(control.stopped.isEmpty())
    }
}
