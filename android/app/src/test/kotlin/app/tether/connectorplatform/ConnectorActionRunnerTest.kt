package app.tether.connectorplatform

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectorActionRunnerTest {
    private class FakeApp(
        var projects: List<ConnectorProject> =
            listOf(ConnectorProject("p1", "tether"), ConnectorProject("p2", "Notes")),
    ) : ConnectorApp {
        var outcome: StartOutcome = StartOutcome.Started("s1")
        val started = mutableListOf<Pair<String, String>>()
        val marks = mutableListOf<String>()
        val approved = mutableListOf<ApprovalTarget>()
        val denied = mutableListOf<ApprovalTarget>()
        val stopped = mutableListOf<String>()
        var stopResult = true

        override fun projects() = projects

        override suspend fun start(
            project: ConnectorProject,
            firstMessage: String,
            via: String,
        ): StartOutcome {
            started += project.id to firstMessage
            marks += via
            return outcome
        }

        override fun approve(target: ApprovalTarget): Boolean = approved.add(target)

        override fun deny(target: ApprovalTarget): Boolean = denied.add(target)

        override fun stop(sessionId: String): Boolean {
            stopped += sessionId
            return stopResult
        }

        override fun snapshot() = AppSnapshot(listOf("Fix the tests"), 2)
    }

    private class FakeOutbox : ConnectorOutbox {
        val sent = mutableListOf<Pair<String, String>>()
        val tokens = mutableMapOf<String, ApprovalTarget>()

        override fun sendText(
            chatId: String,
            text: String,
        ) {
            sent += chatId to text
        }

        override fun resolveApproval(token: String): ApprovalTarget? = tokens.remove(token)
    }

    private object Texts : ConnectorTexts {
        override fun via() = "[via test]"

        override fun paired() = "paired"

        override fun noProjects() = "no projects"

        override fun projectList(names: List<String>) =
            names.mapIndexed { i, n -> "${i + 1} $n" }.joinToString("|")

        override fun noMatch(query: String) = "no match $query"

        override fun started(projectName: String) = "started in $projectName"

        override fun noKey() = "no key"

        override fun noModels() = "no models"

        override fun startFailed() = "start failed"

        override fun stopped() = "stopped"

        override fun nothingToStop() = "nothing to stop"

        override fun status(snapshot: AppSnapshot) =
            "running ${snapshot.runningTitles.size} pending ${snapshot.pendingApprovals}"
    }

    private fun runner(
        app: FakeApp = FakeApp(),
        outbox: FakeOutbox = FakeOutbox(),
    ) = Triple(ConnectorActionRunner(app, outbox, Texts), app, outbox)

    @Test
    fun `a task starts in the project named by number and the chat hears the title`() =
        runTest {
            val (runner, app, outbox) = runner()

            runner.run(ConnectorAction.StartTask("c1", "2", "write notes"))

            assertEquals(listOf("p2" to "write notes"), app.started)
            assertEquals(listOf("c1" to "started in Notes"), outbox.sent)
        }

    @Test
    fun `a task is marked with the words of the connector that carried it`() =
        runTest {
            val (runner, app, _) = runner()

            runner.run(ConnectorAction.StartTask("c1", "1", "write notes"))

            assertEquals(listOf("[via test]"), app.marks)
        }

    @Test
    fun `a task starts in the project named by its name ignoring case`() =
        runTest {
            val (runner, app, _) = runner()

            runner.run(ConnectorAction.StartTask("c1", "TETHER", "fix it"))

            assertEquals(listOf("p1" to "fix it"), app.started)
        }

    @Test
    fun `an unknown project starts nothing and says so`() =
        runTest {
            val (runner, app, outbox) = runner()

            runner.run(ConnectorAction.StartTask("c1", "9", "fix it"))
            runner.run(ConnectorAction.StartTask("c1", "nope", "fix it"))

            assertTrue(app.started.isEmpty())
            assertEquals(listOf("c1" to "no match 9", "c1" to "no match nope"), outbox.sent)
        }

    @Test
    fun `with no projects the chat is told and nothing starts`() =
        runTest {
            val (runner, app, outbox) = runner(FakeApp(projects = emptyList()))

            runner.run(ConnectorAction.StartTask("c1", "1", "fix it"))

            assertTrue(app.started.isEmpty())
            assertEquals(listOf("c1" to "no projects"), outbox.sent)
        }

    @Test
    fun `a start that fails tells the chat why`() =
        runTest {
            val app = FakeApp().apply { outcome = StartOutcome.NoKey }
            val (runner, _, outbox) = runner(app)

            runner.run(ConnectorAction.StartTask("c1", "1", "x"))
            app.outcome = StartOutcome.NoModels
            runner.run(ConnectorAction.StartTask("c1", "1", "x"))
            app.outcome = StartOutcome.Failed
            runner.run(ConnectorAction.StartTask("c1", "1", "x"))

            assertEquals(
                listOf("c1" to "no key", "c1" to "no models", "c1" to "start failed"),
                outbox.sent,
            )
        }

    @Test
    fun `approve and deny answer the call a token maps to, once`() =
        runTest {
            val (runner, app, outbox) = runner()
            val target = ApprovalTarget("s1", "t1")
            outbox.tokens["a"] = target
            outbox.tokens["b"] = ApprovalTarget("s2", "t2")

            runner.run(ConnectorAction.Approve("a"))
            runner.run(ConnectorAction.Approve("a"))
            runner.run(ConnectorAction.Deny("b"))
            runner.run(ConnectorAction.Deny("unknown"))

            assertEquals(listOf(target), app.approved)
            assertEquals(listOf(ApprovalTarget("s2", "t2")), app.denied)
        }

    @Test
    fun `stop ends the session this chat started last, once`() =
        runTest {
            val (runner, app, outbox) = runner()
            runner.run(ConnectorAction.StartTask("c1", "1", "x"))
            outbox.sent.clear()

            runner.run(ConnectorAction.Stop("c1"))
            runner.run(ConnectorAction.Stop("c1"))
            runner.run(ConnectorAction.Stop("c2"))

            assertEquals(listOf("s1"), app.stopped)
            assertEquals(
                listOf("c1" to "stopped", "c1" to "nothing to stop", "c2" to "nothing to stop"),
                outbox.sent,
            )
        }

    @Test
    fun `projects and status and paired reply to the chat that asked`() =
        runTest {
            val (runner, _, outbox) = runner()

            runner.run(ConnectorAction.ListProjects("c1"))
            runner.run(ConnectorAction.Status("c2"))
            runner.run(ConnectorAction.Paired("c3"))

            assertEquals(
                listOf("c1" to "1 tether|2 Notes", "c2" to "running 1 pending 2", "c3" to "paired"),
                outbox.sent,
            )
        }

    @Test
    fun `matching handles numbers names spaces and bad input`() {
        val projects = listOf(ConnectorProject("p1", "tether"), ConnectorProject("p2", "My Notes"))

        assertEquals("p1", matchProject(projects, " 1 ")?.id)
        assertEquals("p2", matchProject(projects, "my notes")?.id)
        assertNull(matchProject(projects, "0"))
        assertNull(matchProject(projects, "-1"))
        assertNull(matchProject(projects, "3"))
        assertNull(matchProject(projects, ""))
    }
}
