package app.tether.storage.resources

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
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

    private fun newVm(intervalMs: Long = RESOURCE_REFRESH_MS) =
        ResourceUsageViewModel(gateway = gateway, io = dispatcher, intervalMs = intervalMs)

    /** Starts the poll loop the way the card does while the screen is started. */
    private fun CoroutineScope.startPolling(vm: ResourceUsageViewModel): Job =
        launch { vm.pollWhileVisible() }

    @Test
    fun the_refresh_interval_is_two_seconds() {
        assertEquals(2_000L, RESOURCE_REFRESH_MS)
    }

    @Test
    fun the_readout_is_read_as_soon_as_the_screen_starts() =
        runTest(dispatcher) {
            val vm = newVm()
            val poll = startPolling(vm)
            runCurrent()
            assertFalse(vm.state.value.loading)
            assertEquals(sampleResources(), vm.state.value.usage)
            assertEquals(1, gateway.reads)
            poll.cancel()
        }

    @Test
    fun it_refreshes_on_each_tick_while_active() =
        runTest(dispatcher) {
            val vm = newVm()
            val poll = startPolling(vm)
            runCurrent()
            assertEquals(1, gateway.reads)

            advanceTimeBy(RESOURCE_REFRESH_MS - 1)
            runCurrent()
            assertEquals(1, gateway.reads)

            advanceTimeBy(1)
            runCurrent()
            assertEquals(2, gateway.reads)

            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(3, gateway.reads)
            poll.cancel()
        }

    @Test
    fun it_stops_when_the_screen_is_hidden() =
        runTest(dispatcher) {
            val vm = newVm()
            val poll = startPolling(vm)
            runCurrent()
            assertEquals(1, gateway.reads)

            poll.cancel()
            advanceTimeBy(RESOURCE_REFRESH_MS * 5)
            runCurrent()
            assertEquals(1, gateway.reads)
            assertTrue(poll.isCancelled)
        }

    @Test
    fun a_failing_read_shows_unavailable_and_the_next_tick_still_runs() =
        runTest(dispatcher) {
            gateway.result = null
            val vm = newVm()
            val poll = startPolling(vm)
            runCurrent()
            assertTrue(vm.state.value.failed)
            assertNull(vm.state.value.usage)
            assertFalse(vm.state.value.loading)

            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(2, gateway.reads)
            assertTrue(vm.state.value.failed)
            assertNull(vm.state.value.usage)

            gateway.result = sampleResources()
            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(3, gateway.reads)
            assertFalse(vm.state.value.failed)
            assertEquals(sampleResources(), vm.state.value.usage)
            poll.cancel()
        }

    @Test
    fun a_refresh_that_arrives_during_a_read_is_skipped() =
        runTest(dispatcher) {
            val vm = newVm()
            gateway.onRead = { read -> if (read == 2) vm.refresh() }
            val poll = startPolling(vm)
            runCurrent()

            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(2, gateway.reads)

            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(3, gateway.reads)
            assertEquals(1, gateway.maxInFlight)
            poll.cancel()
        }

    @Test
    fun refresh_reads_now_without_waiting_for_the_next_tick() =
        runTest(dispatcher) {
            val vm = newVm()
            vm.refresh()
            runCurrent()
            assertEquals(1, gateway.reads)
            assertEquals(sampleResources(), vm.state.value.usage)
        }

    @Test
    fun cpu_use_shows_after_the_second_read() =
        runTest(dispatcher) {
            var now = 0L
            gateway.onRead = { count ->
                gateway.result = sampleResources().copy(cpuTimeMs = count * 500L)
            }
            val vm =
                ResourceUsageViewModel(
                    gateway = gateway,
                    io = dispatcher,
                    intervalMs = RESOURCE_REFRESH_MS,
                    clockMs = { now },
                )
            val poll = startPolling(vm)
            runCurrent()
            assertNull(vm.state.value.cpuPercent)
            now = 2_000L
            advanceTimeBy(RESOURCE_REFRESH_MS)
            runCurrent()
            assertEquals(25, vm.state.value.cpuPercent)
            poll.cancel()
        }
}
