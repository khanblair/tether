package app.tether.platform

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AgentPlatformTest {
    @After
    fun clearRegistry() {
        AgentSessionRegistry.clearForTests()
    }

    @Test
    fun serviceStartsForFirstRunAndStopsAfterLastRun() {
        val events = mutableListOf<String>()
        val tracker =
            AgentRunServiceTracker(
                object : AgentServiceController {
                    override fun start() {
                        events += "start"
                    }

                    override fun stop() {
                        events += "stop"
                    }
                },
            )

        tracker.start()
        tracker.start()
        tracker.stop()
        assertEquals(listOf("start"), events)
        tracker.stop()
        assertEquals(listOf("start", "stop"), events)
    }

    @Test
    fun runNotificationUsesSessionAndProgress() {
        assertEquals(
            AgentRunNotificationContent("Review", "Workspace · step 2"),
            buildAgentRunNotificationContent("Review", "Workspace", "step 2"),
        )
    }

    @Test
    fun stopActionRoutesToTheRegisteredSession() {
        val control = FakeControl()
        AgentSessionRegistry.register("session", "Title", "Project", control)

        assertTrue(AgentSessionRegistry.stop("session"))
        assertEquals(1, control.stops)
    }

    private class FakeControl : AgentSessionControl {
        var stops = 0

        override fun stop() {
            stops++
        }

        override fun approve(toolCallId: String) = Unit

        override fun deny(toolCallId: String) = Unit

        override fun setAppForeground(foreground: Boolean) = Unit

        override fun lastReply(): String = ""
    }
}
