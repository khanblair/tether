package app.tether.scheduleplatform

import app.tether.core.generated.ScheduleDraftView
import app.tether.schedules.ScheduleDraft
import app.tether.schedules.ScheduleFrequency
import app.tether.schedules.SchedulePermission
import app.tether.schedules.ScheduleRecurrence
import app.tether.schedules.ScheduleRunStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleDraftMappingTest {
    private val weekly =
        ScheduleDraft(
            title = "Weekly cost",
            prompt = "Report cost",
            projectId = "project",
            provider = "OPENAI",
            modelId = "model",
            recurrence =
                ScheduleRecurrence(
                    frequency = ScheduleFrequency.Weekly,
                    hour = 8,
                    minute = 30,
                    dayOfWeek = 5,
                ),
            timeZoneId = "Africa/Kampala",
            requiresNetwork = true,
            permissionMode = SchedulePermission.Plan,
            maxSpendMinor = 250L,
        )

    @Test
    fun weekly_draft_round_trips_through_the_core_view() {
        assertEquals(weekly, weekly.toView().toDraft())
    }

    @Test
    fun bypass_round_trips_through_the_core_view() {
        val bypass = weekly.copy(permissionMode = SchedulePermission.Bypass)

        assertEquals("bypass", bypass.toView().permissionMode)
        assertEquals(bypass, bypass.toView().toDraft())
    }

    @Test
    fun daily_draft_round_trips_without_a_day_of_week() {
        val daily =
            weekly.copy(
                recurrence = ScheduleRecurrence(ScheduleFrequency.Daily, hour = 9, minute = 0),
                permissionMode = SchedulePermission.Plan,
                maxSpendMinor = null,
            )
        assertEquals(daily, daily.toView().toDraft())
    }

    @Test
    fun frequency_is_sent_to_core_in_lower_case() {
        assertEquals("weekly", weekly.toView().frequency)
    }

    @Test
    fun unknown_permission_mode_from_core_falls_back_to_ask() {
        assertEquals(
            SchedulePermission.Ask,
            view(permissionMode = "something_new").toDraft().permissionMode,
        )
    }

    @Test
    fun unknown_frequency_from_core_falls_back_to_daily() {
        assertEquals(
            ScheduleFrequency.Daily,
            view(frequency = "hourly").toDraft().recurrence.frequency,
        )
    }

    @Test
    fun run_status_strings_map_to_run_statuses() {
        assertEquals(ScheduleRunStatus.Blocked, "blocked".toStatus())
        assertEquals(ScheduleRunStatus.Missed, "missed".toStatus())
        assertEquals(ScheduleRunStatus.WaitingApproval, "waiting_approval".toStatus())
    }

    @Test(expected = IllegalStateException::class)
    fun unknown_run_status_is_rejected() {
        "not_a_status".toStatus()
    }

    private fun view(
        frequency: String = "weekly",
        permissionMode: String = "ask",
    ) = ScheduleDraftView(
        templateId = null,
        title = "Title",
        prompt = "Prompt",
        projectId = "project",
        provider = "OPENAI",
        modelId = "model",
        frequency = frequency,
        hour = 8u,
        minute = 30u,
        dayOfWeek = 5u,
        timeZoneId = "Africa/Kampala",
        requiresNetwork = false,
        permissionMode = permissionMode,
        maxSpendMinor = null,
    )

    @Test
    fun a_task_with_no_project_is_ready_unless_it_came_from_a_template() {
        assertFalse(projectMissing("", null) { error("a blank project is never looked up") })
        assertTrue(projectMissing("", "weekly-cost-and-usage") { error("not looked up") })
        assertFalse(projectMissing("project", null) { true })
        assertTrue(projectMissing("project", null) { false })
    }
}
