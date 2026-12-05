package app.tether.scheduleplatform

import android.content.Intent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleReceiversTest {
    @Test
    fun boot_time_zone_and_time_set_re_register_alarms() {
        assertTrue(isRescheduleAction(Intent.ACTION_BOOT_COMPLETED))
        assertTrue(isRescheduleAction(Intent.ACTION_TIMEZONE_CHANGED))
        assertTrue(isRescheduleAction(Intent.ACTION_TIME_CHANGED))
    }

    @Test
    fun other_broadcasts_do_not_re_register_alarms() {
        assertFalse(isRescheduleAction(null))
        assertFalse(isRescheduleAction(ACTION_SCHEDULE_DUE))
        assertFalse(isRescheduleAction(Intent.ACTION_TIME_TICK))
    }

    @Test
    fun due_alarm_names_its_task() {
        assertEquals("task-1", dueTaskId(ACTION_SCHEDULE_DUE, "task-1"))
    }

    @Test
    fun due_alarm_without_a_task_id_is_ignored() {
        assertNull(dueTaskId(ACTION_SCHEDULE_DUE, null))
    }

    @Test
    fun other_actions_carrying_a_task_id_are_ignored() {
        assertNull(dueTaskId(Intent.ACTION_BOOT_COMPLETED, "task-1"))
        assertNull(dueTaskId(null, "task-1"))
    }
}
