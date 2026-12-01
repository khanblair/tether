package app.tether.storage.archive

import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.FakeArchiveFiles
import app.tether.storage.FakeStorageGateway
import app.tether.storage.StorageFailure
import kotlinx.coroutines.Dispatchers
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
import java.io.IOException

@OptIn(ExperimentalCoroutinesApi::class)
class RestoreArchiveViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val storage = FakeStorageGateway()
    private val files = FakeArchiveFiles()
    private val picked = ArchiveUri("content://picked.zip")

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun newVm() =
        RestoreArchiveViewModel(
            projectId = "p1",
            projectName = "Api",
            storage = storage,
            files = files,
            io = dispatcher,
        )

    @Test
    fun a_matching_file_restores_the_project_and_deletes_the_copy() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(RestoreStep.Restored, vm.state.value.step)
            assertEquals(listOf(picked), files.copiedIn)
            val copy = storage.lastRestore?.second
            assertEquals("p1" to copy, storage.lastRestore)
            assertTrue(copy in files.deleted)
        }

    @Test
    fun a_file_that_is_not_the_saved_one_fails_as_a_mismatch_and_deletes_the_copy() =
        runTest(dispatcher) {
            storage.failure = StorageFailure.ArchiveMismatch
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(RestoreStep.Failed(RestoreProblem.Mismatch), vm.state.value.step)
            assertEquals(1, files.deleted.size)
        }

    @Test
    fun a_project_that_is_not_archived_fails_as_not_archived() =
        runTest(dispatcher) {
            storage.failure = StorageFailure.NotArchived
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(RestoreStep.Failed(RestoreProblem.NotArchived), vm.state.value.step)
        }

    @Test
    fun a_picked_file_that_cannot_be_copied_fails_without_calling_the_core() =
        runTest(dispatcher) {
            files.copyInFailure = IOException("gone")
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(RestoreStep.Failed(RestoreProblem.Other), vm.state.value.step)
            assertTrue(storage.calls.none { it == "restoreProjectArchive" })
        }

    @Test
    fun a_second_pick_while_restoring_is_ignored() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onPicked(picked)
            vm.onPicked(ArchiveUri("content://other.zip"))
            advanceUntilIdle()
            assertEquals(listOf(picked), files.copiedIn)
        }
}
