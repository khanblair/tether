package app.tether.storage.archive

import app.tether.projectarchive.ArchiveReason
import app.tether.projectarchive.ArchiveResult
import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.FakeArchiveFiles
import app.tether.projectarchive.FakeProjectArchiveGateway
import app.tether.storage.ArchiveVerify
import app.tether.storage.FakeStorageGateway
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFreed
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.IOException

@OptIn(ExperimentalCoroutinesApi::class)
class ArchiveToFileViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val storage =
        FakeStorageGateway(
            verifyResult =
                ArchiveVerify(
                    files = 2L,
                    bytes = 500L,
                    sha256 = "expected",
                    notArchived = emptyList(),
                ),
        )
    private val projects = FakeProjectArchiveGateway()
    private val files = FakeArchiveFiles()
    private val hashed = mutableListOf<String>()
    private var hashResult = "expected"
    private var onHash: () -> Unit = {}
    private val saved = ArchiveUri("content://saved.zip")

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun newVm() =
        ArchiveToFileViewModel(
            projectId = "p1",
            projectName = "Api",
            storage = storage,
            projects = projects,
            files = files,
            clock = { 1_000L },
            hashFile = {
                hashed += it.path
                onHash()
                hashResult
            },
            io = dispatcher,
        )

    @Test
    fun a_matching_copy_is_confirmed_then_removed_with_the_verified_zip() =
        runTest(dispatcher) {
            storage.freed = StorageFreed(bytesFreed = 4_096L, itemsRemoved = 2L)
            val vm = newVm()
            vm.onIncludeIgnoredChange(true)
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            val confirm = vm.state.value.step as ArchiveToFileStep.Confirm
            assertEquals(files.nameValue, confirm.savedName)
            assertEquals(2_048L, confirm.savedBytes)
            val zip = projects.exportCalls.single()
            assertTrue(zip.includeIgnored)
            assertEquals(zip.destPath, storage.lastVerify?.second)
            assertEquals(
                zip.destPath,
                files.copiedOut
                    .single()
                    .first.path,
            )
            assertEquals(listOf(saved), files.copiedIn)
            assertEquals(listOf("verifyProjectArchive"), storage.calls)
            assertTrue(hashed.single() in files.deleted)

            vm.onRemoveFiles()
            advanceUntilIdle()
            assertEquals(ArchiveToFileStep.Done(4_096L), vm.state.value.step)
            assertEquals("p1" to files.nameValue, storage.lastArchive)
            assertEquals(
                listOf("verifyProjectArchive", "archiveProjectFiles"),
                storage.calls,
            )
            assertTrue(zip.destPath in files.deleted)
            assertFalse(vm.state.value.removing)
        }

    @Test
    fun a_saved_copy_with_a_different_hash_stops_before_removal_and_deletes_the_temps() =
        runTest(dispatcher) {
            hashResult = "tampered"
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.NotChecked), vm.state.value.step)
            assertFalse("archiveProjectFiles" in storage.calls)
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
            assertTrue(hashed.single() in files.deleted)
        }

    @Test
    fun a_verify_mismatch_stops_the_save_and_deletes_the_zip() =
        runTest(dispatcher) {
            storage.failure = StorageFailure.ArchiveMismatch
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.Changed), vm.state.value.step)
            assertTrue(files.copiedOut.isEmpty())
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
        }

    @Test
    fun a_failed_export_says_the_project_could_not_be_archived() =
        runTest(dispatcher) {
            projects.exportResult = ArchiveResult.Failed(ArchiveReason.WriteFailed)
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.Other), vm.state.value.step)
            assertTrue(storage.calls.isEmpty())
        }

    @Test
    fun a_saved_file_that_cannot_be_written_fails_and_deletes_the_zip() =
        runTest(dispatcher) {
            files.copyOutFailure = IOException("denied")
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.Other), vm.state.value.step)
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
        }

    @Test
    fun cancel_during_the_save_stops_at_the_next_step_and_deletes_the_temps() =
        runTest(dispatcher) {
            val vm = newVm()
            onHash = { vm.onClose() }
            vm.onDestinationChosen(saved)
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Explain, vm.state.value.step)
            assertFalse("archiveProjectFiles" in storage.calls)
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
            assertTrue(hashed.single() in files.deleted)
        }

    @Test
    fun closing_the_confirmation_deletes_the_zip_and_removes_nothing() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()
            vm.onClose()
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Explain, vm.state.value.step)
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
            assertFalse("archiveProjectFiles" in storage.calls)
        }

    @Test
    fun removal_is_only_possible_on_the_confirmation_step() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onRemoveFiles()
            advanceUntilIdle()
            assertEquals(ArchiveToFileStep.Explain, vm.state.value.step)
            assertFalse("archiveProjectFiles" in storage.calls)
        }

    @Test
    fun a_busy_session_during_removal_shows_busy_and_deletes_the_zip() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()
            storage.failure = StorageFailure.Busy
            vm.onRemoveFiles()
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.Busy), vm.state.value.step)
            assertFalse(vm.state.value.removing)
            assertTrue(projects.exportCalls.single().destPath in files.deleted)
        }

    @Test
    fun a_file_that_is_not_the_archive_of_the_project_stops_removal_as_changed() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onDestinationChosen(saved)
            advanceUntilIdle()
            storage.failure = StorageFailure.ArchiveMismatch
            vm.onRemoveFiles()
            advanceUntilIdle()

            assertEquals(ArchiveToFileStep.Failed(ArchiveProblem.Changed), vm.state.value.step)
        }
}
