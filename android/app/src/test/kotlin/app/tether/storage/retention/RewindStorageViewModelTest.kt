package app.tether.storage.retention

import app.tether.storage.FakeStorageGateway
import app.tether.storage.Retention
import app.tether.storage.RetentionResult
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFreed
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class RewindStorageViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(
        gateway: FakeStorageGateway,
        size: Long = 2048L,
    ): RewindStorageViewModel =
        RewindStorageViewModel(
            gateway = gateway,
            usageBytes = { size },
            io = dispatcher,
            now = { 1_000L },
        ).also { dispatcher.scheduler.advanceUntilIdle() }

    @Test
    fun loading_reads_the_saved_choice_and_the_size() {
        val gateway = FakeStorageGateway(savedRetention = Retention(90, 365))

        val vm = viewModel(gateway, size = 2048L)

        assertTrue("retention" in gateway.calls)
        assertEquals(Retention(90, 365), vm.state.value.retention)
        assertEquals(2048L, vm.state.value.sizeBytes)
    }

    @Test
    fun choosing_ninety_days_keeps_the_chat_history_choice() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 365))
        val vm = viewModel(gateway)

        vm.chooseCheckpointDays(90)
        dispatcher.scheduler.advanceUntilIdle()

        assertTrue("setRetention" in gateway.calls)
        assertEquals(Retention(90, 365), gateway.savedRetention)
        assertEquals(
            90,
            vm.state.value.retention
                ?.checkpointDays,
        )
    }

    @Test
    fun choosing_the_saved_choice_saves_nothing() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 0))
        val vm = viewModel(gateway)

        vm.chooseCheckpointDays(30)
        dispatcher.scheduler.advanceUntilIdle()

        assertFalse("setRetention" in gateway.calls)
    }

    @Test
    fun a_failed_save_keeps_the_saved_choice_and_shows_the_failure() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 365))
        val vm = viewModel(gateway)
        gateway.failure = StorageFailure.Other

        vm.chooseCheckpointDays(90)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(StorageFailure.Other, vm.state.value.failure)
        assertEquals(
            30,
            vm.state.value.retention
                ?.checkpointDays,
        )
        assertEquals(Retention(30, 365), gateway.savedRetention)
    }

    @Test
    fun removing_unused_data_reports_the_bytes_freed() {
        val gateway = FakeStorageGateway(freed = StorageFreed(bytesFreed = 512L, itemsRemoved = 2L))
        val vm = viewModel(gateway)

        vm.removeUnusedData()
        dispatcher.scheduler.advanceUntilIdle()

        assertTrue("pruneUnusedRewindData" in gateway.calls)
        assertEquals(RewindOutcome.Removed(512L), vm.state.value.outcome)
        assertFalse(vm.state.value.busy)
    }

    @Test
    fun removing_unused_data_reports_nothing_to_remove_when_zero_bytes_come_back() {
        val gateway = FakeStorageGateway(freed = StorageFreed(bytesFreed = 0L, itemsRemoved = 0L))
        val vm = viewModel(gateway)

        vm.removeUnusedData()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(RewindOutcome.NothingToRemove, vm.state.value.outcome)
    }

    @Test
    fun removing_older_data_waits_for_the_confirmation() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 0))
        val vm = viewModel(gateway)

        vm.requestRemoveOlder()
        dispatcher.scheduler.advanceUntilIdle()

        assertTrue(vm.state.value.confirmRemoveOlder)
        assertFalse("applyRetention" in gateway.calls)
    }

    @Test
    fun dismissing_the_confirmation_removes_nothing() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 0))
        val vm = viewModel(gateway)
        vm.requestRemoveOlder()

        vm.dismissRemoveOlder()
        dispatcher.scheduler.advanceUntilIdle()

        assertFalse(vm.state.value.confirmRemoveOlder)
        assertFalse("applyRetention" in gateway.calls)
    }

    @Test
    fun removing_older_data_runs_only_after_the_confirmation() {
        val gateway =
            FakeStorageGateway(
                savedRetention = Retention(30, 0),
                retentionResult =
                    RetentionResult(
                        checkpointsPruned = 3L,
                        blobBytesFreed = 100L,
                        sessionsDeleted = 0L,
                    ),
            )
        val vm = viewModel(gateway)
        vm.requestRemoveOlder()
        assertFalse("applyRetention" in gateway.calls)

        vm.confirmRemoveOlder()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(1, gateway.calls.count { it == "applyRetention" })
        assertEquals(RewindOutcome.Removed(100L), vm.state.value.outcome)
        assertFalse(vm.state.value.confirmRemoveOlder)
    }

    @Test
    fun removing_older_data_is_not_offered_for_ever() {
        val gateway = FakeStorageGateway(savedRetention = Retention(0, 0))
        val vm = viewModel(gateway)

        vm.requestRemoveOlder()
        vm.confirmRemoveOlder()
        dispatcher.scheduler.advanceUntilIdle()

        assertFalse(vm.state.value.canRemoveOlder)
        assertFalse(vm.state.value.confirmRemoveOlder)
        assertFalse("applyRetention" in gateway.calls)
    }

    @Test
    fun a_failed_read_shows_the_failure_and_no_choice() {
        val gateway = FakeStorageGateway(failure = StorageFailure.Busy)

        val vm = viewModel(gateway)

        assertEquals(StorageFailure.Busy, vm.state.value.failure)
        assertNull(vm.state.value.retention)
    }

    @Test
    fun a_failed_cleanup_shows_the_failure_and_stops_the_busy_state() {
        val gateway = FakeStorageGateway(savedRetention = Retention(30, 0))
        val vm = viewModel(gateway)
        gateway.failure = StorageFailure.Unavailable

        vm.removeUnusedData()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(StorageFailure.Unavailable, vm.state.value.failure)
        assertFalse(vm.state.value.busy)
        assertNull(vm.state.value.outcome)
    }
}
