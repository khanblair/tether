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
}
