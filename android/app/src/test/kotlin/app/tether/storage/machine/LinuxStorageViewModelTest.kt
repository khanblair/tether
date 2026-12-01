package app.tether.storage.machine

import app.tether.storage.FakeStorageGateway
import app.tether.storage.LinuxStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFreed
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
class LinuxStorageViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val usage =
        LinuxStorage(rootBytes = 800L, cacheBytes = 200L, previousBytes = 50L, otherBytes = 10L)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.model(
        gateway: FakeStorageGateway,
        running: () -> Boolean = { false },
        onRemoved: () -> Unit = {},
    ): LinuxStorageViewModel {
        val vm = LinuxStorageViewModel(gateway, running, onRemoved, io = dispatcher)
        advanceUntilIdle()
        return vm
    }

    @Test
    fun usage_loads_when_the_screen_opens() =
        runTest(dispatcher) {
            val vm = model(FakeStorageGateway(linux = usage))
            assertEquals(usage, vm.state.value.usage)
            assertFalse(vm.state.value.loadFailed)
        }

    @Test
    fun removing_the_download_calls_the_gateway_and_reloads_the_usage() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage, freed = StorageFreed(200L, 1L))
            val vm = model(gateway)
            vm.open(LinuxSheet.RemoveDownload)
            vm.confirm()
            advanceUntilIdle()
            assertTrue(gateway.calls.contains("removeLinuxDownloadCache"))
            assertEquals(2, gateway.calls.count { it == "linuxUsage" })
            assertEquals(200L, vm.state.value.removedBytes)
            assertNull(vm.state.value.sheet)
        }

    @Test
    fun removing_the_previous_version_calls_its_own_gateway_method() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage, freed = StorageFreed(50L, 1L))
            val vm = model(gateway)
            vm.open(LinuxSheet.RemovePrevious)
            vm.confirm()
            advanceUntilIdle()
            assertTrue(gateway.calls.contains("removeLinuxPreviousRoot"))
            assertFalse(gateway.calls.contains("removeLinuxMode"))
        }

    @Test
    fun full_removal_is_blocked_while_linux_runs() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage)
            var removed = false
            val vm = model(gateway, running = { true }, onRemoved = { removed = true })
            vm.open(LinuxSheet.RemoveAll)
            assertTrue(vm.state.value.linuxRunning)
            vm.confirm()
            advanceUntilIdle()
            assertFalse(gateway.calls.contains("removeLinuxMode"))
            assertFalse(removed)
            assertEquals(LinuxSheet.RemoveAll, vm.state.value.sheet)
        }

    @Test
    fun full_removal_runs_when_linux_is_stopped_and_reports_it() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage, freed = StorageFreed(1060L, 9L))
            var removed = 0
            val vm = model(gateway, running = { false }, onRemoved = { removed++ })
            vm.open(LinuxSheet.RemoveAll)
            assertFalse(vm.state.value.linuxRunning)
            vm.confirm()
            advanceUntilIdle()
            assertTrue(gateway.calls.contains("removeLinuxMode"))
            assertEquals(1, removed)
            assertEquals(1060L, vm.state.value.removedBytes)
            assertNull(vm.state.value.sheet)
        }

    @Test
    fun a_failed_removal_keeps_the_sheet_open_with_the_failure() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage)
            val vm = model(gateway)
            gateway.failure = StorageFailure.Busy
            vm.open(LinuxSheet.RemoveDownload)
            vm.confirm()
            advanceUntilIdle()
            assertEquals(StorageFailure.Busy, vm.state.value.failure)
            assertEquals(LinuxSheet.RemoveDownload, vm.state.value.sheet)
            assertFalse(vm.state.value.busy)
            assertNull(vm.state.value.removedBytes)
        }

    @Test
    fun a_failed_full_removal_does_not_report_linux_removed() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(linux = usage)
            var removed = false
            val vm = model(gateway, onRemoved = { removed = true })
            gateway.failure = StorageFailure.Other
            vm.open(LinuxSheet.RemoveAll)
            vm.confirm()
            advanceUntilIdle()
            assertEquals(StorageFailure.Other, vm.state.value.failure)
            assertFalse(removed)
        }
}
