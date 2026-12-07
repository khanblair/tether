package app.tether.session

import app.tether.R
import app.tether.home.ProjectSummary
import app.tether.home.ProjectsSource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class MoveToProjectViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val fixture = SheetFixture()
    private val moved = mutableListOf<String>()

    private val projects =
        listOf(
            project(id = "old", name = "Old app", lastActivityAt = 1_000L),
            project(id = "new", name = "Tether", lastActivityAt = 9_000L),
        )

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun project(
        id: String,
        name: String,
        lastActivityAt: Long,
    ) = ProjectSummary(
        id = id,
        name = name,
        branch = "main",
        uncommitted = 0,
        lastActivityAt = lastActivityAt,
        running = false,
    )

    private fun source(list: List<ProjectSummary>) =
        object : ProjectsSource {
            override fun projects(): List<ProjectSummary> = list
        }

    private fun TestScope.model(list: List<ProjectSummary> = projects): MoveToProjectViewModel {
        val vm =
            MoveToProjectViewModel(
                deps = fixture.deps,
                source = source(list),
                onMoved = { name -> moved += name },
                io = dispatcher,
            )
        advanceUntilIdle()
        return vm
    }

    @Test
    fun the_projects_load_most_recently_active_first() =
        runTest {
            val vm = model()
            assertEquals(
                listOf("new", "old"),
                vm.state.value.projects
                    ?.map { it.id },
            )
        }

    @Test
    fun a_successful_move_calls_the_gateway_and_reports_the_project_name() =
        runTest {
            val vm = model()
            vm.move("new")
            advanceUntilIdle()

            assertEquals(listOf("moveToProject:new"), fixture.settings.calls)
            assertEquals(listOf("Tether"), moved)
            assertNull(vm.state.value.failure)
        }

    @Test
    fun a_busy_move_stays_open_and_shows_the_busy_text() =
        runTest {
            val vm = model()
            fixture.settings.failNext = SessionSettingsException(SessionFailure.BUSY)

            vm.move("new")
            advanceUntilIdle()

            assertEquals(SessionFailure.BUSY, vm.state.value.failure)
            assertFalse(vm.state.value.moving)
            assertEquals(R.string.session_move_busy, moveFailureTextRes(SessionFailure.BUSY))
            assertTrue(moved.isEmpty())
        }

    @Test
    fun an_archived_project_and_other_failures_get_their_own_text() {
        assertEquals(
            R.string.session_move_archived_project,
            moveFailureTextRes(SessionFailure.PROJECT_ARCHIVED),
        )
        assertEquals(R.string.session_move_failed, moveFailureTextRes(SessionFailure.OTHER))
        assertEquals(R.string.session_move_failed, moveFailureTextRes(SessionFailure.NOT_A_CHAT))
    }

    @Test
    fun a_second_pick_while_a_move_runs_does_nothing() =
        runTest {
            val vm = model()

            vm.move("new")
            vm.move("old")
            advanceUntilIdle()

            assertEquals(listOf("moveToProject:new"), fixture.settings.calls)
            assertEquals(listOf("Tether"), moved)
        }

    @Test
    fun a_pick_before_the_projects_load_does_nothing() =
        runTest {
            val vm =
                MoveToProjectViewModel(
                    deps = fixture.deps,
                    source = source(projects),
                    onMoved = { name -> moved += name },
                    io = dispatcher,
                )

            vm.move("new")
            advanceUntilIdle()

            assertTrue(fixture.settings.calls.isEmpty())
        }
}
