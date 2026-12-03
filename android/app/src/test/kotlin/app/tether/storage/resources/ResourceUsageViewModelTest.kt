package app.tether.storage.resources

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
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ResourceUsageViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeResourceGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun newVm() = ResourceUsageViewModel(gateway = gateway, io = dispatcher)

    @Test
    fun the_readout_is_read_when_the_screen_opens() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            assertFalse(vm.state.value.loading)
            assertEquals(sampleResources(), vm.state.value.usage)
            assertEquals(1, gateway.reads)
        }

    @Test
    fun refresh_reads_the_readout_again() =
        runTest(dispatcher) {
            val vm = newVm()
            advanceUntilIdle()
            vm.refresh()
            advanceUntilIdle()
            assertEquals(2, gateway.reads)
        }

    @Test
    fun a_failed_read_shows_the_failure_and_no_numbers() =
        runTest(dispatcher) {
            gateway.result = null
            val vm = newVm()
            advanceUntilIdle()
            assertTrue(vm.state.value.failed)
            assertNull(vm.state.value.usage)
            assertFalse(vm.state.value.loading)
        }
}
