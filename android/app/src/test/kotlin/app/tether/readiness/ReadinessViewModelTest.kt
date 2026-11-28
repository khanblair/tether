package app.tether.readiness

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ReadinessViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = kotlinx.coroutines.Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = kotlinx.coroutines.Dispatchers.resetMain()

    @Test
    fun summary_line_is_ready_for_zero_issues_and_counts_one_and_three() {
        assertEquals(ReadinessSummary.Ready, readinessSummary(0))
        assertEquals(ReadinessSummary.NeedsFixes(1), readinessSummary(1))
        assertEquals(ReadinessSummary.NeedsFixes(3), readinessSummary(3))
    }

    @Test
    fun load_reads_the_selected_project() =
        runTest {
            val gateway = FakeReadinessGateway(report = report("p"))
            val viewModel = ReadinessViewModel(gateway, "p", dispatcher)

            assertEquals(ReadinessContent.Loading, viewModel.state.value.content)
            advanceUntilIdle()

            assertEquals(ReadinessContent.Loaded(report("p")), viewModel.state.value.content)
            assertEquals(listOf("p"), gateway.projectIds)
        }

    @Test
    fun a_failed_load_is_visible_and_can_be_retried() =
        runTest {
            val gateway = FakeReadinessGateway(failure = ReadinessFailure.Unavailable)
            val viewModel = ReadinessViewModel(gateway, "p", dispatcher)
            advanceUntilIdle()

            assertEquals(
                ReadinessContent.Failed(ReadinessFailure.Unavailable),
                viewModel.state.value.content,
            )
            gateway.failure = null
            gateway.nextReport = report("p", issueCount = 1)
            viewModel.refresh()
            advanceUntilIdle()

            assertEquals(
                ReadinessContent.Loaded(report("p", issueCount = 1)),
                viewModel.state.value.content,
            )
        }

    @Test
    fun refresh_reads_the_current_report_again() =
        runTest {
            val gateway = FakeReadinessGateway(report = report("p"))
            val viewModel = ReadinessViewModel(gateway, "p", dispatcher)
            advanceUntilIdle()
            gateway.nextReport = report("p", issueCount = 3)

            viewModel.refresh()
            advanceUntilIdle()

            assertEquals(2, gateway.projectIds.size)
            assertEquals(
                ReadinessContent.Loaded(report("p", issueCount = 3)),
                viewModel.state.value.content,
            )
        }

    @Test
    fun no_project_does_not_call_the_gateway() =
        runTest {
            val gateway = FakeReadinessGateway(report = report("p"))
            val viewModel = ReadinessViewModel(gateway, null, dispatcher)

            assertEquals(ReadinessContent.NoProject, viewModel.state.value.content)
            viewModel.refresh()
            advanceUntilIdle()

            assertTrue(gateway.projectIds.isEmpty())
        }

    private fun report(
        projectId: String,
        issueCount: Int = 0,
    ): ReadinessReport =
        ReadinessReport(
            projectName = projectId,
            workspaceOpen = true,
            sandboxPrograms = listOf("git"),
            linux = LinuxReadiness.Ready,
            linuxNetwork = true,
            repository = true,
            branch = "main",
            remote = "origin",
            githubUser = "khanblair",
            identitySet = true,
            mode = "Auto",
            skills = 2,
            issues = List(issueCount) { issue(it) },
        )

    private fun issue(index: Int) =
        ReadinessIssue(
            kind = ReadinessIssueKind.NetworkOff,
            text = "Issue $index",
            fix = "Fix it",
        )

    private class FakeReadinessGateway(
        var report: ReadinessReport? = null,
        var nextReport: ReadinessReport? = null,
        var failure: ReadinessFailure? = null,
    ) : ReadinessGateway {
        val projectIds = mutableListOf<String>()

        override fun report(projectId: String): ReadinessReport {
            projectIds += projectId
            val error = failure
            if (error != null) throw ReadinessCallFailed(error)
            return nextReport ?: report ?: error("report missing")
        }
    }
}
