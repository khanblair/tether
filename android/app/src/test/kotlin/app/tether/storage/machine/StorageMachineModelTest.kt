package app.tether.storage.machine

import app.tether.linux.LinuxActivityState
import app.tether.storage.PackStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StorageMachineModelTest {
    @Test
    fun linux_is_running_when_a_shell_is_open_or_a_process_runs() {
        assertTrue(isLinuxRunning(activity(shellOpen = true, processes = 0)))
        assertTrue(isLinuxRunning(activity(shellOpen = false, processes = 2)))
        assertFalse(isLinuxRunning(activity(shellOpen = false, processes = 0)))
    }

    @Test
    fun packs_sort_largest_first() {
        val packs = listOf(pack("small", "1", 10L), pack("big", "1", 900L), pack("mid", "2", 300L))
        assertEquals(listOf("big", "mid", "small"), sortedPacks(packs).map { it.id })
    }

    @Test
    fun old_versions_exist_only_when_a_pack_has_two_versions() {
        assertFalse(hasOldVersions(emptyList()))
        assertFalse(hasOldVersions(listOf(pack("a", "1", 1L), pack("b", "1", 1L))))
        assertTrue(hasOldVersions(listOf(pack("a", "1", 1L), pack("a", "2", 1L))))
    }

    @Test
    fun a_storage_exception_keeps_its_failure_and_other_errors_are_other() {
        val busy = StorageFailureException(StorageFailure.Busy)
        assertEquals(StorageFailure.Busy, failureOf(busy))
        assertEquals(StorageFailure.Other, failureOf(IllegalStateException("x")))
        assertEquals(StorageFailure.Other, failureOf(null))
    }

    private fun activity(
        shellOpen: Boolean,
        processes: Int,
    ) = LinuxActivityState(shellOpen = shellOpen, runningProcesses = processes, linuxReady = true)

    private fun pack(
        id: String,
        version: String,
        bytes: Long,
    ) = PackStorage(id = id, version = version, bytes = bytes)
}
