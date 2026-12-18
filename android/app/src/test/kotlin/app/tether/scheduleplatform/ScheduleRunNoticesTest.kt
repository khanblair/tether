package app.tether.scheduleplatform

import app.tether.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleRunNoticesTest {
    @Test
    fun approval_wait_wins_over_success() {
        assertEquals(
            R.string.scheduled_approval_title,
            finishedTitleRes(success = true, awaitingApproval = true),
        )
        assertEquals(
            R.string.scheduled_approval_title,
            finishedTitleRes(success = false, awaitingApproval = true),
        )
    }

    @Test
    fun completed_run_shows_the_finished_title() {
        assertEquals(
            R.string.scheduled_finished_title,
            finishedTitleRes(success = true, awaitingApproval = false),
        )
    }

    @Test
    fun failed_or_paused_run_shows_the_attention_title() {
        assertEquals(
            R.string.scheduled_failed_title,
            finishedTitleRes(success = false, awaitingApproval = false),
        )
    }

    @Test
    fun running_and_result_notice_ids_stay_in_their_own_ranges() {
        listOf("task-1", "task-2", "a much longer task id").forEach { taskId ->
            val running = ScheduleRunNotices.notificationId(taskId)
            val result = ScheduleRunNotices.resultNotificationId(taskId)
            assertTrue(running in 7_200..23_583)
            assertTrue(result in 30_000..46_383)
            assertNotEquals(running, result)
        }
    }

    @Test
    fun notification_id_is_stable_for_one_task() {
        assertEquals(
            ScheduleRunNotices.notificationId("task-1"),
            ScheduleRunNotices.notificationId("task-1"),
        )
    }

    @Test
    fun a_result_keeps_its_text_when_the_glimpse_is_on() {
        val result = RunResult("t1", "Summary", success = true, reply = "Done", reason = "why")

        assertEquals(result, result.withGlimpse(true))
    }

    @Test
    fun a_result_loses_its_text_but_not_its_name_when_the_glimpse_is_off() {
        val result = RunResult("t1", "Summary", success = true, reply = "Done", reason = "why")

        val shown = result.withGlimpse(false)

        assertEquals("", shown.reply)
        assertEquals(null, shown.reason)
        assertEquals("Summary", shown.taskTitle)
        assertTrue(shown.success)
    }
}
