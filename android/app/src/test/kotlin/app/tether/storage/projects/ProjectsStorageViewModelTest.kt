package app.tether.storage.projects

import app.tether.storage.DeleteFiles
import app.tether.storage.DeleteProjectResult
import app.tether.storage.FakeStorageGateway
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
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
class ProjectsStorageViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val alpha = project("alpha", "Alpha", filesBytes = 400L, historyBytes = 100L)
    private val beta = project("beta", "Beta", filesBytes = 900L, inPrivate = false)
    private val gamma = project("gamma", "Gamma", filesBytes = 50L)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun project(
        id: String,
        name: String,
        filesBytes: Long,
        historyBytes: Long = 0L,
        inPrivate: Boolean = true,
    ) = ProjectStorage(
        projectId = id,
        name = name,
        filesBytes = filesBytes,
        sessionCount = 2L,
        historyBytes = historyBytes,
        inPrivateStorage = inPrivate,
    )

    private fun TestScope.model(
        gateway: FakeStorageGateway,
        onDeleted: (String, Long) -> Unit = { _, _ -> },
    ): ProjectsStorageViewModel {
        val vm = ProjectsStorageViewModel(gateway, onDeleted, io = dispatcher)
        advanceUntilIdle()
        return vm
    }

    @Test
    fun loading_sorts_the_projects_by_total_size() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(gamma, alpha, beta))
            val vm = model(gateway)
            assertEquals(
                listOf("Beta", "Alpha", "Gamma"),
                vm.state.value.projects
                    ?.map { it.name },
            )
        }

    @Test
    fun a_failed_load_shows_the_failure_and_no_list() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(failure = StorageFailure.Unavailable)
            val vm = model(gateway)
            assertNull(vm.state.value.projects)
            assertTrue(vm.state.value.loadFailed)
        }

    @Test
    fun a_private_delete_removes_the_files_reloads_and_reports_the_freed_size() =
        runTest(dispatcher) {
            val gateway =
                FakeStorageGateway(
                    projects = listOf(alpha, beta),
                    deleteResult = DeleteProjectResult(400L, 100L),
                )
            var reported: Pair<String, Long>? = null
            val vm = model(gateway) { name, freed -> reported = name to freed }
            vm.open(alpha)
            vm.choose(ProjectSheetStep.ConfirmDelete)
            vm.confirmDelete()
            advanceUntilIdle()

            assertEquals("alpha" to DeleteFiles.Delete, gateway.lastDelete)
            assertEquals(2, gateway.calls.count { it == "projects" })
            assertEquals(
                listOf("Beta"),
                vm.state.value.projects
                    ?.map { it.name },
            )
            assertNull(vm.state.value.selected)
            assertEquals("Alpha" to 500L, reported)
        }

    @Test
    fun removing_an_external_project_keeps_its_files() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(beta))
            val vm = model(gateway)
            vm.open(beta)
            vm.choose(ProjectSheetStep.ConfirmKeep)
            vm.confirmDelete()
            advanceUntilIdle()

            assertEquals("beta" to DeleteFiles.Keep, gateway.lastDelete)
        }

    @Test
    fun a_busy_project_keeps_the_sheet_open_and_the_row() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(alpha))
            val vm = model(gateway)
            gateway.failure = StorageFailure.Busy
            vm.open(alpha)
            vm.choose(ProjectSheetStep.ConfirmDelete)
            vm.confirmDelete()
            advanceUntilIdle()

            assertEquals(alpha, vm.state.value.selected)
            assertEquals(ProjectDeleteFailure.Busy, vm.state.value.failure)
            assertNull(vm.state.value.busyProjectId)
            assertEquals(
                listOf("Alpha"),
                vm.state.value.projects
                    ?.map { it.name },
            )
        }

    @Test
    fun any_other_failure_is_shown_and_the_sheet_stays_open() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(alpha))
            val vm = model(gateway)
            gateway.failure = StorageFailure.Other
            vm.open(alpha)
            vm.choose(ProjectSheetStep.ConfirmDelete)
            vm.confirmDelete()
            advanceUntilIdle()

            assertEquals(ProjectDeleteFailure.Other, vm.state.value.failure)
            assertEquals(alpha, vm.state.value.selected)
        }

    @Test
    fun a_second_confirm_while_a_delete_runs_does_nothing() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(alpha))
            val vm = model(gateway)
            vm.open(alpha)
            vm.choose(ProjectSheetStep.ConfirmDelete)
            vm.confirmDelete()
            vm.confirmDelete()
            advanceUntilIdle()

            assertEquals(1, gateway.calls.count { it == "deleteProject" })
        }

    @Test
    fun dismiss_does_nothing_while_a_delete_runs() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(projects = listOf(alpha))
            val vm = model(gateway)
            vm.open(alpha)
            vm.choose(ProjectSheetStep.ConfirmDelete)
            vm.confirmDelete()
            vm.dismiss()
            assertEquals(alpha, vm.state.value.selected)
            advanceUntilIdle()
            assertFalse(
                vm.state.value.projects
                    .orEmpty()
                    .contains(alpha),
            )
        }
}
