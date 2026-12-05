package app.tether.scheduleplatform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleRunCommandTest {
    private val stop = ScheduleRunService.ACTION_STOP
    private val run = ScheduleRunService.ACTION_RUN

    @Test
    fun stop_stops_a_running_task() {
        assertEquals(RunCommand.Stop, runCommand(stop, alreadyRunning = true))
    }

    @Test
    fun stop_for_a_task_that_is_not_running_is_still_a_stop() {
        assertEquals(RunCommand.Stop, runCommand(stop, alreadyRunning = false))
    }

    @Test
    fun run_starts_a_task_that_is_not_running() {
        assertEquals(RunCommand.Start, runCommand(run, alreadyRunning = false))
    }

    @Test
    fun duplicate_run_for_a_running_task_starts_no_second_run() {
        assertEquals(RunCommand.Ignore, runCommand(run, alreadyRunning = true))
    }

    @Test
    fun missing_or_unknown_action_does_nothing() {
        assertEquals(RunCommand.Ignore, runCommand(null, alreadyRunning = false))
        assertEquals(RunCommand.Ignore, runCommand("app.tether.other", alreadyRunning = false))
    }

    @Test
    fun only_the_missed_status_is_a_missed_run() {
        assertTrue(isMissedRun("missed"))
        listOf("queued", "running", "blocked", "completed", "failed", "stopped").forEach {
            assertFalse(it, isMissedRun(it))
        }
    }
}
