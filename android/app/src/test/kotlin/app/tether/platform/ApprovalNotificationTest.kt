package app.tether.platform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ApprovalNotificationTest {
    @Test
    fun collapsedTargetIsReadableAndExpandedTargetStaysExact() {
        val target = "/workspace/" + "a".repeat(150)
        val content = buildApprovalNotificationContent("Shell", target, "Run this command")

        assertEquals(121, content.collapsed.length)
        assertTrue(content.collapsed.endsWith("…"))
        assertEquals("Run this command\n\n$target", content.expanded)
    }

    @Test
    fun blankSummaryStillShowsExactTarget() {
        val content = buildApprovalNotificationContent("Read", "/tmp/file", " ")

        assertEquals("/tmp/file", content.collapsed)
        assertEquals("/tmp/file", content.expanded)
    }

    @Test
    fun approvalActionsRouteThroughTheSessionRegistry() {
        val control = FakeControl()
        AgentSessionRegistry.register("session", "Title", "Project", control)

        assertTrue(routeApproval("app.tether.platform.ALLOW_APPROVAL", "session", "call-1"))
        assertTrue(routeApproval("app.tether.platform.DENY_APPROVAL", "session", "call-2"))
        assertEquals(listOf("allow:call-1", "deny:call-2"), control.answers)
        AgentSessionRegistry.clearForTests()
    }

    private class FakeControl : AgentSessionControl {
        val answers = mutableListOf<String>()

        override fun stop() = Unit

        override fun approve(toolCallId: String) {
            answers += "allow:$toolCallId"
        }

        override fun deny(toolCallId: String) {
            answers += "deny:$toolCallId"
        }

        override fun setAppForeground(foreground: Boolean) = Unit

        override fun lastReply(): String = ""
    }
}
