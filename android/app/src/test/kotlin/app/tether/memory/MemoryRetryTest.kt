package app.tether.memory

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

@OptIn(ExperimentalCoroutinesApi::class)
class MemoryRetryTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun selecting_the_selected_tab_reads_the_file_again() =
        runTest(dispatcher) {
            val gateway = FakeMemoryGateway(mapOf(MemoryFile.Memory to "First"))
            val vm = MemoryViewModel(gateway, dispatcher)
            advanceUntilIdle()
            gateway.files[MemoryFile.Memory] = "Second"
            vm.select(MemoryFile.Memory)
            advanceUntilIdle()
            assertEquals(listOf("Second"), vm.state.value.entries)
        }

    @Test
    fun a_repeated_tap_after_a_failed_read_clears_the_error_and_loads() =
        runTest(dispatcher) {
            val gateway = FakeMemoryGateway(mapOf(MemoryFile.Memory to "Kept"))
            gateway.readFailure = AreaFailure(AreaProblem.Unavailable)
            val vm = MemoryViewModel(gateway, dispatcher)
            advanceUntilIdle()
            assertTrue(vm.state.value.readFailed)

            vm.select(MemoryFile.Memory)
            advanceUntilIdle()
            assertFalse(vm.state.value.readFailed)
            assertFalse(vm.state.value.loading)
            assertEquals(listOf("Kept"), vm.state.value.entries)
        }

    @Test
    fun retry_reads_again_after_a_failed_read() =
        runTest(dispatcher) {
            val gateway = FakeMemoryGateway(mapOf(MemoryFile.User to "Likes tea"))
            gateway.readFailure = AreaFailure(AreaProblem.Unavailable)
            val vm = MemoryViewModel(gateway, dispatcher)
            advanceUntilIdle()
            vm.select(MemoryFile.User)
            advanceUntilIdle()
            vm.retry()
            advanceUntilIdle()
            assertFalse(vm.state.value.readFailed)
            assertEquals(listOf("Likes tea"), vm.state.value.entries)
        }
}
