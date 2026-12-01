package app.tether.storage.retention

import app.tether.storage.FakeStorageGateway
import app.tether.storage.ProjectStorage
import app.tether.storage.Retention
import app.tether.storage.StorageFailure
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
import org.junit.Before
import org.junit.Test

private fun project(
    id: String,
    name: String,
    historyBytes: Long,
) = ProjectStorage(
    projectId = id,
    name = name,
    filesBytes = 1L,
    sessionCount = 1L,
    historyBytes = historyBytes,
    inPrivateStorage = true,
)

@OptIn(ExperimentalCoroutinesApi::class)
class HistoryStorageViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(gateway: FakeStorageGateway): HistoryStorageViewModel =
        HistoryStorageViewModel(gateway, io = dispatcher).also {
            dispatcher.scheduler.advanceUntilIdle()
        }

    @Test
    fun loading_lists_only_projects_with_chats_largest_first() {
        val gateway =
            FakeStorageGateway(
                projects =
                    listOf(
                        project("a", "Alpha", historyBytes = 0L),
                        project("b", "Beta", historyBytes = 300L),
                        project("c", "Gamma", historyBytes = 900L),
                    ),
            )

        val vm = viewModel(gateway)

        assertEquals(
            listOf("Gamma", "Beta"),
            vm.state.value.projects
                .map { it.name },
        )
    }

    @Test
    fun a_shorter_choice_asks_before_it_is_saved() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 180))
        val vm = viewModel(gateway)

        vm.chooseHistoryDays(90)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(90, vm.state.value.pendingDays)
        assertFalse("setRetention" in gateway.calls)
        assertEquals(Retention(7, 180), gateway.savedRetention)
    }

    @Test
    fun confirming_a_shorter_choice_saves_it_and_keeps_the_rewind_choice() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 180))
        val vm = viewModel(gateway)
        vm.chooseHistoryDays(90)

        vm.confirmShorterChoice()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(Retention(7, 90), gateway.savedRetention)
        assertEquals(Retention(7, 90), vm.state.value.retention)
        assertNull(vm.state.value.pendingDays)
    }

    @Test
    fun dismissing_a_shorter_choice_saves_nothing() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 180))
        val vm = viewModel(gateway)
        vm.chooseHistoryDays(90)

        vm.dismissShorterChoice()
        dispatcher.scheduler.advanceUntilIdle()

        assertNull(vm.state.value.pendingDays)
        assertFalse("setRetention" in gateway.calls)
        assertEquals(Retention(7, 180), gateway.savedRetention)
    }

    @Test
    fun a_longer_choice_saves_at_once() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 90))
        val vm = viewModel(gateway)

        vm.chooseHistoryDays(365)
        dispatcher.scheduler.advanceUntilIdle()

        assertNull(vm.state.value.pendingDays)
        assertEquals(Retention(7, 365), gateway.savedRetention)
    }

    @Test
    fun for_ever_saves_at_once_because_it_is_the_longest_choice() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 180))
        val vm = viewModel(gateway)

        vm.chooseHistoryDays(0)
        dispatcher.scheduler.advanceUntilIdle()

        assertNull(vm.state.value.pendingDays)
        assertEquals(Retention(7, 0), gateway.savedRetention)
    }

    @Test
    fun a_failed_save_shows_the_failure_and_keeps_the_saved_choice() {
        val gateway = FakeStorageGateway(savedRetention = Retention(7, 90))
        val vm = viewModel(gateway)
        gateway.failure = StorageFailure.Other

        vm.chooseHistoryDays(365)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(StorageFailure.Other, vm.state.value.failure)
        assertEquals(Retention(7, 90), gateway.savedRetention)
    }
}
