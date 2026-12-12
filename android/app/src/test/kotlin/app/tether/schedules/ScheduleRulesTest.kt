package app.tether.schedules

import app.tether.core.generated.ProviderView
import app.tether.session.ModelRef
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleRulesTest {
    @Test
    fun a_template_draft_takes_the_provider_and_id_of_the_model_it_is_given() {
        val template =
            task("template", ScheduleRunStatus.Completed, 0L).draft.copy(
                provider = "",
                modelId = "",
                templateId = "daily-project-briefing",
            )

        val filled = template.withModel(ModelRef(ProviderView.OPEN_AI, "model-1"))

        assertEquals("OPEN_AI", filled.provider)
        assertEquals("model-1", filled.modelId)
        assertEquals("daily-project-briefing", filled.templateId)
        assertEquals(template.prompt, filled.prompt)
    }

    @Test
    fun only_a_project_or_a_model_is_fixed_in_the_editor() {
        val fixed = ScheduleRequirement.entries.filter { it.fixedInEditor() }

        assertEquals(listOf(ScheduleRequirement.Project, ScheduleRequirement.Model), fixed)
    }

    @Test
    fun valid_weekly_form_keeps_zone_day_budget_and_permission() {
        val draft =
            ScheduleForm(
                title = " Weekly review ",
                prompt = " Summarize open issues ",
                projectId = "project",
                provider = "OPENAI",
                modelId = "model",
                frequency = ScheduleFrequency.Weekly,
                hour = "08",
                minute = "30",
                dayOfWeek = 5,
                timeZoneId = "Africa/Kampala",
                requiresNetwork = true,
                permissionMode = SchedulePermission.Plan,
                maxSpendMinor = "250",
            ).toDraft()

        assertEquals("Weekly review", draft?.title)
        assertEquals(5, draft?.recurrence?.dayOfWeek)
        assertEquals("Africa/Kampala", draft?.timeZoneId)
        assertEquals(250L, draft?.maxSpendMinor)
        assertEquals(SchedulePermission.Plan, draft?.permissionMode)
    }

    @Test
    fun invalid_time_and_spend_never_create_a_draft() {
        val valid =
            ScheduleForm(
                title = "Run",
                prompt = "Check status",
                projectId = "project",
                provider = "OPENAI",
                modelId = "model",
            )
        assertNull(valid.copy(hour = "24").toDraft())
        assertNull(valid.copy(minute = "60").toDraft())
        assertNull(valid.copy(timeZoneId = "Nowhere/Unknown").toDraft())
        assertNull(valid.copy(maxSpendMinor = "-1").toDraft())
        assertNull(valid.copy(prompt = " ").toDraft())
    }

    @Test
    fun needs_attention_filter_and_next_run_sort_use_saved_statuses() {
        val tasks =
            listOf(
                task("completed", ScheduleRunStatus.Completed, 100L),
                task("late", ScheduleRunStatus.Delayed, 300L),
                task("approval", ScheduleRunStatus.WaitingApproval, 200L),
            )
        val state =
            ScheduleLibraryState(
                tasks = tasks,
                filter = ScheduleListFilter.NeedsAttention,
            )
        assertEquals(listOf("approval", "late"), visibleTasks(state).map { it.id })
        assertTrue(visibleTasks(state.copy(query = "missing")).isEmpty())
    }

    private fun task(
        id: String,
        status: ScheduleRunStatus,
        next: Long,
    ): ScheduleTask =
        ScheduleTask(
            id = id,
            draft =
                ScheduleDraft(
                    title = id,
                    prompt = "Prompt",
                    projectId = "project",
                    provider = "OPENAI",
                    modelId = "model",
                    recurrence = ScheduleRecurrence(ScheduleFrequency.Daily, 9, 0),
                    timeZoneId = "UTC",
                    requiresNetwork = false,
                    permissionMode = SchedulePermission.Ask,
                    maxSpendMinor = null,
                ),
            enabled = true,
            nextRunAtMillis = next,
            lastRunAtMillis = null,
            lastStatus = status,
            runningRunId = null,
        )
}
