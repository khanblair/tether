package app.tether.storage.backup

import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.FakeArchiveFiles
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
class BackupRestoreViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val backup = FakeBackupGateway()
    private val files = FakeArchiveFiles()
    private val picked = ArchiveUri("content://picked/tether-backup.tetherbackup")

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun newVm() = BackupRestoreViewModel(backup = backup, files = files, io = dispatcher)

    private fun encryptedPreview(missing: List<String> = emptyList()) =
        backup.preview.copy(encrypted = true, missingKeys = missing)

    @Test
    fun a_wrong_passphrase_keeps_the_field_then_the_right_one_opens_the_preview() =
        runTest(dispatcher) {
            backup.preview = encryptedPreview()
            backup.correctPassphrase = "right pass"
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(RestoreStep.NeedPassphrase(wrong = false), vm.state.value.step)

            vm.setPassphrase("nope")
            vm.submitPassphrase()
            advanceUntilIdle()
            assertEquals(RestoreStep.NeedPassphrase(wrong = true), vm.state.value.step)
            assertEquals("nope", vm.state.value.passphrase)

            vm.setPassphrase("right pass")
            vm.submitPassphrase()
            advanceUntilIdle()
            assertEquals(RestoreStep.Preview(backup.preview), vm.state.value.step)
        }

    @Test
    fun a_corrupt_file_fails_and_nothing_is_staged() =
        runTest(dispatcher) {
            backup.corrupt = true
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            val failed = vm.state.value.step as RestoreStep.Failed
            assertEquals(BackupFailure.Corrupt, failed.failure)
            assertTrue(backup.calls.none { it.startsWith("stage") })
        }

    @Test
    fun a_file_that_cannot_be_copied_fails_as_io() =
        runTest(dispatcher) {
            files.copyInFailure = IOException("gone")
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            assertEquals(BackupFailure.Io, (vm.state.value.step as RestoreStep.Failed).failure)
        }

    @Test
    fun missing_keys_are_listed_in_the_preview() =
        runTest(dispatcher) {
            backup.preview = backup.preview.copy(missingKeys = listOf("github-token", "openai"))
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            val step = vm.state.value.step as RestoreStep.Preview
            assertEquals(listOf("github-token", "openai"), step.preview.missingKeys)
        }

    @Test
    fun staging_then_cancelling_deletes_the_copy_and_resets_the_screen() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            vm.confirmRestore()
            advanceUntilIdle()
            assertTrue(vm.state.value.step is RestoreStep.Staged)
            assertEquals(1, files.deleted.size)

            vm.cancel()
            advanceUntilIdle()
            assertTrue("cancel" in backup.calls)
            assertEquals(RestoreStep.Pick, vm.state.value.step)
        }

    @Test
    fun leaving_one_project_out_stages_only_the_others() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            vm.toggleProject("p2")
            vm.confirmRestore()
            advanceUntilIdle()
            assertEquals(listOf("p1"), backup.lastSelection)
        }

    @Test
    fun a_passphrase_is_sent_to_the_stage_call_only_for_an_encrypted_backup() =
        runTest(dispatcher) {
            backup.preview = encryptedPreview()
            backup.correctPassphrase = "right pass"
            val vm = newVm()
            vm.onPicked(picked)
            advanceUntilIdle()
            vm.setPassphrase("right pass")
            vm.submitPassphrase()
            advanceUntilIdle()
            vm.confirmRestore()
            advanceUntilIdle()
            assertEquals("right pass", backup.lastStagePassphrase)
        }
}
