package app.tether.storage.backup

import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.FakeArchiveFiles
import app.tether.storage.FakeStorageGateway
import app.tether.storage.ProjectStorage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.time.ZoneOffset

@OptIn(ExperimentalCoroutinesApi::class)
class BackupCreateViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val storage =
        FakeStorageGateway(
            projects =
                listOf(
                    ProjectStorage("p1", "Api", 100L, 1L, 10L, true),
                    ProjectStorage("p2", "Web", 200L, 2L, 20L, true),
                ),
        )
    private val backup = FakeBackupGateway()
    private val files = FakeArchiveFiles()
    private val save = ArchiveUri("content://save/tether-backup.tetherbackup")

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun newVm() =
        BackupCreateViewModel(
            storage = storage,
            backup = backup,
            files = files,
            nowMs = { 0L },
            zone = ZoneOffset.UTC,
            io = dispatcher,
        )

    @Test
    fun a_plain_backup_of_every_project_is_written_to_the_picked_file() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.onPicked(save)
            advanceUntilIdle()
            val plain = BackupRequest(null, includeHistory = true, passphrase = null)
            assertEquals(plain, backup.lastRequest)
            assertEquals(CreateStep.Done(backup.summary), vm.state.value.step)
            assertEquals(1, files.copiedOut.size)
            assertEquals(save, files.copiedOut.single().second)
        }

    @Test
    fun the_cache_copy_is_deleted_after_the_copy_out() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.onPicked(save)
            advanceUntilIdle()
            val cached =
                files.copiedOut
                    .single()
                    .first.path
            assertTrue(cached in files.deleted)
        }

    @Test
    fun a_passphrase_mismatch_blocks_create_and_writes_nothing() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.setPassphraseOn(true)
            vm.setPassphrase("long enough one")
            vm.setConfirm("long enough two")
            assertEquals(CreateBlock.PassphraseMismatch, createBlockFor(vm.state.value))
            vm.onPicked(save)
            advanceUntilIdle()
            assertNull(backup.lastRequest)
            assertEquals(CreateStep.Editing, vm.state.value.step)
        }

    @Test
    fun a_passphrase_under_the_minimum_length_is_blocked() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.setPassphraseOn(true)
            vm.setPassphrase("short")
            vm.setConfirm("short")
            assertEquals(CreateBlock.PassphraseTooShort, createBlockFor(vm.state.value))
        }

    @Test
    fun a_matching_passphrase_is_sent_with_the_request() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.setPassphraseOn(true)
            vm.setPassphrase("long enough one")
            vm.setConfirm("long enough one")
            vm.onPicked(save)
            advanceUntilIdle()
            assertEquals("long enough one", backup.lastRequest?.passphrase)
        }

    @Test
    fun leaving_one_project_out_sends_only_the_other_ids() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.toggleProject("p2")
            vm.onPicked(save)
            advanceUntilIdle()
            assertEquals(listOf("p1"), backup.lastRequest?.projectIds)
        }

    @Test
    fun choosing_no_project_blocks_create() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.toggleAllProjects()
            assertEquals(CreateBlock.NothingSelected, createBlockFor(vm.state.value))
        }

    @Test
    fun a_failed_create_reports_the_failure_and_deletes_the_cache_copy() =
        runTest(dispatcher) {
            backup.createFailure = BackupFailure.Busy
            val vm = newVm()
            advanceUntilIdle()
            vm.onPicked(save)
            advanceUntilIdle()
            assertEquals(BackupFailure.Busy, (vm.state.value.step as CreateStep.Failed).failure)
            assertEquals(1, files.deleted.size)
            assertTrue(files.copiedOut.isEmpty())
        }
}
