package app.tether.schedules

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

@OptIn(ExperimentalCoroutinesApi::class)
class ScheduleDetailViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun run_now_calls_the_gateway_and_reads_the_task_again() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha")))
        val model = ScheduleDetailViewModel(gateway, "alpha")
        dispatcher.scheduler.advanceUntilIdle()

        model.runNow()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(1, gateway.calls.count { it == "runNow:alpha" })
        assertEquals(2, gateway.calls.count { it == "get:alpha" })
        assertFalse(model.state.value.busy)
        assertNull(model.state.value.failure)
    }

    @Test
    fun a_running_run_is_read_again_until_it_ends() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha")))
        gateway.history = listOf(run(ScheduleRunStatus.Running))
        val model = ScheduleDetailViewModel(gateway, "alpha")
        dispatcher.scheduler.runCurrent()
        val before = model.state.value.history
        assertEquals(ScheduleRunStatus.Running, before.single().status)

        gateway.history = listOf(run(ScheduleRunStatus.Completed))
        dispatcher.scheduler.advanceTimeBy(REFRESH + 1)
        dispatcher.scheduler.runCurrent()

        val after = model.state.value.history
        assertEquals(ScheduleRunStatus.Completed, after.single().status)
        val reads = gateway.calls.count { it == "history:alpha" }
        dispatcher.scheduler.advanceTimeBy(REFRESH * 5)
        dispatcher.scheduler.runCurrent()
        assertEquals(reads, gateway.calls.count { it == "history:alpha" })
    }

    @Test
    fun a_finished_history_starts_no_watcher() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha")))
        gateway.history = listOf(run(ScheduleRunStatus.Failed))
        ScheduleDetailViewModel(gateway, "alpha")
        dispatcher.scheduler.runCurrent()
        val reads = gateway.calls.count { it == "history:alpha" }

        dispatcher.scheduler.advanceTimeBy(REFRESH * 5)
        dispatcher.scheduler.runCurrent()

        assertEquals(reads, gateway.calls.count { it == "history:alpha" })
    }

    @Test
    fun a_failed_run_now_shows_the_run_error() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha")))
        val model = ScheduleDetailViewModel(gateway, "alpha")
        dispatcher.scheduler.advanceUntilIdle()
        gateway.failure = IllegalStateException("core unavailable")

        model.runNow()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(ScheduleDetailFailure.Run, model.state.value.failure)
        assertFalse(model.state.value.busy)
    }

    private companion object {
        const val REFRESH = ScheduleDetailViewModel.ACTIVE_RUN_REFRESH_MILLIS
    }

    private fun run(status: ScheduleRunStatus) =
        ScheduleRun(
            id = "run-1",
            taskId = "alpha",
            status = status,
            scheduledAtMillis = 1L,
            startedAtMillis = 1L,
            finishedAtMillis = null,
            reason = null,
            sessionId = null,
        )
}
