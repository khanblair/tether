package app.tether.connectorplatform

import app.tether.core.generated.ApprovalKindView
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.ToolCallStatusView
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ConnectorEventsTest {
    private class Recorder : ConnectorAnnouncer {
        val calls = mutableListOf<String>()

        override fun announceApproval(
            sessionTitle: String,
            tool: String,
            target: String,
            sessionId: String,
            toolCallId: String,
        ) {
            calls += "approval $sessionTitle|$tool|$target|$sessionId|$toolCallId"
        }

        override fun announceResult(
            sessionTitle: String,
            status: String,
            lastReply: String,
        ) {
            calls += "result $sessionTitle|$status|${lastReply.length}"
        }

        override fun answeredInApp(
            sessionId: String,
            toolCallId: String,
            approved: Boolean,
        ) {
            calls += "answered $sessionId|$toolCallId|$approved"
        }

        override fun expireSessionApprovals(sessionId: String) {
            calls += "expire $sessionId"
        }
    }

    private object Texts : ConnectorEventTexts {
        override fun result(
            end: TurnEnd,
            reason: String?,
        ) = "${end.name}:${reason.orEmpty()}"
    }

    @After
    fun detach() {
        ConnectorRelay.events = null
    }

    private val brief = { SessionBrief("Fix tests", "x".repeat(900)) }

    private fun TestScope.attach(recorder: Recorder): QueuedConnectorEvents {
        val events = QueuedConnectorEvents(this, recorder, Texts)
        ConnectorRelay.events = events
        return events
    }

    @Test
    fun `an approval request is announced with the exact tool and target`() =
        runTest(StandardTestDispatcher()) {
            val recorder = Recorder()
            val events = attach(recorder)

            ConnectorRelay.onEvent(
                CoreEventView.ApprovalRequired(
                    "s1",
                    "t1",
                    ApprovalKindView.TOOL,
                    "bash",
                    "rm -rf build",
                ),
                brief,
            )
            advanceUntilIdle()
            events.close()

            assertEquals(listOf("approval Fix tests|bash|rm -rf build|s1|t1"), recorder.calls)
        }

    @Test
    fun `a finished turn announces a cut reply, then expires that session's approvals`() =
        runTest(StandardTestDispatcher()) {
            val recorder = Recorder()
            val events = attach(recorder)

            ConnectorRelay.onEvent(CoreEventView.TurnFinished("s1"), brief)
            advanceUntilIdle()
            events.close()

            assertEquals(listOf("result Fix tests|Finished:|500", "expire s1"), recorder.calls)
        }

    @Test
    fun `a started tool means approved and an interrupted turn is announced`() =
        runTest(StandardTestDispatcher()) {
            val recorder = Recorder()
            val events = attach(recorder)

            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "t1"), brief)
            ConnectorRelay.onEvent(CoreEventView.TurnInterrupted("s1"), brief)
            advanceUntilIdle()
            events.close()

            assertEquals("answered s1|t1|true", recorder.calls.first())
            assertTrue(recorder.calls.contains("result Fix tests|Interrupted:|500"))
        }

    @Test
    fun `a tool that finishes is reported as answered with a no`() =
        runTest(StandardTestDispatcher()) {
            val recorder = Recorder()
            val events = attach(recorder)

            ConnectorRelay.onEvent(
                CoreEventView.ToolFinished(
                    "s1",
                    "t9",
                    ToolCallStatusView.entries.first(),
                    null,
                    null,
                ),
                brief,
            )
            advanceUntilIdle()
            events.close()

            assertEquals(listOf("answered s1|t9|false"), recorder.calls)
        }

    @Test
    fun `events are announced in the order they arrive`() =
        runTest(StandardTestDispatcher()) {
            val recorder = Recorder()
            val events = attach(recorder)

            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "a"), brief)
            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "b"), brief)
            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "c"), brief)
            advanceUntilIdle()
            events.close()

            assertEquals(
                listOf("answered s1|a|true", "answered s1|b|true", "answered s1|c|true"),
                recorder.calls,
            )
        }

    @Test
    fun `with nothing attached events are dropped`() {
        ConnectorRelay.events = null

        ConnectorRelay.onEvent(CoreEventView.TurnFinished("s1"), brief)
    }

    @Test
    fun `a failing announcement does not stop the next one`() =
        runTest(StandardTestDispatcher()) {
            val failures = mutableListOf<Exception>()
            val calls = mutableListOf<String>()
            val announcer =
                object : ConnectorAnnouncer by Recorder() {
                    override fun answeredInApp(
                        sessionId: String,
                        toolCallId: String,
                        approved: Boolean,
                    ) {
                        if (toolCallId == "bad") error("boom")
                        calls += toolCallId
                    }
                }
            val events =
                QueuedConnectorEvents(this, announcer, Texts, onFailure = { failures += it })
            ConnectorRelay.events = events

            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "bad"), brief)
            ConnectorRelay.onEvent(CoreEventView.ToolStarted("s1", "good"), brief)
            advanceUntilIdle()
            events.close()

            assertEquals(listOf("good"), calls)
            assertEquals(1, failures.size)
        }
}
