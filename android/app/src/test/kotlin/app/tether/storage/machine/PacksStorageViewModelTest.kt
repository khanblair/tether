package app.tether.storage.machine

import app.tether.storage.FakeStorageGateway
import app.tether.storage.PackStorage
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
class PacksStorageViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val small = PackStorage("browser", "1.0", 100L)
    private val big = PackStorage("runner", "2.0", 900L)
    private val oldRunner = PackStorage("runner", "1.0", 400L)

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.model(gateway: FakeStorageGateway): PacksStorageViewModel {
        val vm = PacksStorageViewModel(gateway, io = dispatcher)
        advanceUntilIdle()
        return vm
    }

    @Test
    fun packs_load_largest_first() =
        runTest(dispatcher) {
            val vm = model(FakeStorageGateway(packs = listOf(small, big, oldRunner)))
            assertEquals(
                listOf(big, oldRunner, small),
                vm.state.value.packs,
            )
        }

    @Test
    fun an_empty_list_is_loaded_not_missing() =
        runTest(dispatcher) {
            val vm = model(FakeStorageGateway(packs = emptyList()))
            assertEquals(emptyList<PackStorage>(), vm.state.value.packs)
        }

    @Test
    fun removing_a_pack_passes_its_id_and_version() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(packs = listOf(big), freed = StorageFreed(900L, 1L))
            val vm = model(gateway)
            vm.askRemove(big)
            vm.confirm()
            advanceUntilIdle()
            assertEquals("runner" to "2.0", gateway.lastPackRemoved)
            assertEquals(900L, vm.state.value.removedBytes)
            assertNull(vm.state.value.sheet)
        }

    @Test
    fun pruning_calls_the_gateway_once() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(packs = listOf(big, oldRunner))
            val vm = model(gateway)
            vm.askPrune()
            vm.confirm()
            advanceUntilIdle()
            assertEquals(1, gateway.calls.count { it == "prunePackVersions" })
            assertTrue(vm.state.value.packs != null)
        }

    @Test
    fun a_second_confirm_while_one_runs_does_nothing() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(packs = listOf(big))
            val vm = model(gateway)
            vm.askPrune()
            vm.confirm()
            vm.confirm()
            advanceUntilIdle()
            assertEquals(1, gateway.calls.count { it == "prunePackVersions" })
        }

    @Test
    fun a_failed_removal_keeps_the_sheet_open_with_the_failure() =
        runTest(dispatcher) {
            val gateway = FakeStorageGateway(packs = listOf(big))
            val vm = model(gateway)
            gateway.failure = StorageFailure.Other
            vm.askRemove(big)
            vm.confirm()
            advanceUntilIdle()
            assertEquals(StorageFailure.Other, vm.state.value.failure)
            assertFalse(vm.state.value.busy)
            assertEquals(big, (vm.state.value.sheet as PackSheet.Remove).pack)
        }
}
