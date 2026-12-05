package app.tether.scheduleplatform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ScheduleAlarmsTest {
    private val now = 1_000_000L

    @Test
    fun disabled_task_gets_no_alarm() {
        assertNull(
            alarmTriggerMillis(enabled = false, nextRunAtMillis = now + 60_000L, nowMillis = now),
        )
    }

    @Test
    fun task_without_a_next_run_gets_no_alarm() {
        assertNull(alarmTriggerMillis(enabled = true, nextRunAtMillis = null, nowMillis = now))
    }

    @Test
    fun future_next_run_is_used_as_is() {
        assertEquals(
            now + 60_000L,
            alarmTriggerMillis(enabled = true, nextRunAtMillis = now + 60_000L, nowMillis = now),
        )
    }

    @Test
    fun past_or_current_next_run_fires_after_the_minimum_delay() {
        assertEquals(
            now + 1_000L,
            alarmTriggerMillis(enabled = true, nextRunAtMillis = now - 5_000L, nowMillis = now),
        )
        assertEquals(
            now + 1_000L,
            alarmTriggerMillis(enabled = true, nextRunAtMillis = now, nowMillis = now),
        )
    }

    @Test
    fun clock_change_moves_a_stale_next_run_to_the_new_now() {
        val later = now + 2_000_000L
        assertEquals(
            later + 1_000L,
            alarmTriggerMillis(enabled = true, nextRunAtMillis = now, nowMillis = later),
        )
    }
}
