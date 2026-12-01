package app.tether.storage.reset

import app.tether.storage.FakeStorageGateway
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageFreed
import app.tether.storage.StorageGateway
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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ResetViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun nothingRunsUntilConfirm() =
        runTest(dispatcher) {
            val gateway = CountingGateway(failure = null)
            val viewModel = viewModelWith(gateway)

            advanceUntilIdle()
            assertEquals(ResetUiState(), viewModel.state.value)
            assertEquals(0, gateway.resets)
        }

    @Test
    fun confirmRunsTheResetAndEndsInClosingState() =
        runTest(dispatcher) {
            val gateway = CountingGateway(failure = null)
            val viewModel = viewModelWith(gateway)

            viewModel.confirm()
            assertTrue(viewModel.state.value.busy)
            advanceUntilIdle()

            assertEquals(1, gateway.resets)
            assertTrue(viewModel.state.value.closing)
            assertFalse(viewModel.state.value.busy)
        }

    @Test
    fun coreFailureShowsTheFailedState() =
        runTest(dispatcher) {
            val viewModel = viewModelWith(CountingGateway(failure = StorageFailure.Other))

            viewModel.confirm()
            advanceUntilIdle()

            assertEquals(ResetUiState(failed = true), viewModel.state.value)
        }

    @Test
    fun confirmIsIgnoredWhileBusy() =
        runTest(dispatcher) {
            val gateway = CountingGateway(failure = null)
            val viewModel = viewModelWith(gateway)

            viewModel.confirm()
            viewModel.confirm()
            advanceUntilIdle()

            assertEquals(1, gateway.resets)
        }

    private fun TestScope.viewModelWith(gateway: StorageGateway): ResetViewModel =
        ResetViewModel(
            reset =
                AppDataReset(
                    gateway = gateway,
                    cache = CacheCleaner { 0L },
                    preferences = PreferencesCleaner { 0L },
                    keystore = KeystoreCleaner { true },
                    linux = LinuxStopper {},
                    exit = ProcessExit {},
                    scope = backgroundScope,
                ),
            io = dispatcher,
        )
}

/** A gateway that counts resets and can fail them. */
private class CountingGateway(
    private val failure: StorageFailure?,
) : StorageGateway by FakeStorageGateway() {
    var resets = 0

    override fun resetAllData(): StorageFreed {
        resets++
        failure?.let { throw StorageFailureException(it) }
        return StorageFreed(bytesFreed = 0L, itemsRemoved = 0L)
    }
}
