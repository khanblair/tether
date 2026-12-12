package app.tether.schedules

import app.tether.core.generated.ProviderView
import app.tether.session.ModelChoice
import app.tether.session.ModelGroup
import app.tether.session.ModelRef
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ScheduleEditorViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun a_new_schedule_starts_in_bypass() {
        assertEquals(SchedulePermission.Bypass, ScheduleForm().permissionMode)
    }

    private val runnable =
        ModelChoice("model", "Model", null, null, null, true, false, false)
    private val noTools =
        ModelChoice("plain", "Plain", null, null, null, false, false, false)

    private val valid =
        ScheduleForm(
            title = "Weekly review",
            prompt = "Summarize open issues",
            projectId = "project",
            provider = "OPENAI",
            modelId = "model",
            timeZoneId = "UTC",
        )

    @Test
    fun a_valid_form_builds_the_expected_draft() {
        val form =
            valid.copy(
                title = " Weekly review ",
                prompt = " Summarize open issues ",
                frequency = ScheduleFrequency.Weekly,
                hour = "08",
                minute = "30",
                dayOfWeek = 5,
                timeZoneId = " Africa/Kampala ",
                requiresNetwork = true,
                permissionMode = SchedulePermission.Plan,
                maxSpendMinor = "250",
            )

        val draft = form.toDraft()

        assertNull(form.problem())
        assertEquals("Weekly review", draft?.title)
        assertEquals("Summarize open issues", draft?.prompt)
        assertEquals(ScheduleRecurrence(ScheduleFrequency.Weekly, 8, 30, 5), draft?.recurrence)
        assertEquals("Africa/Kampala", draft?.timeZoneId)
        assertTrue(draft?.requiresNetwork == true)
        assertEquals(SchedulePermission.Plan, draft?.permissionMode)
        assertEquals(250L, draft?.maxSpendMinor)
    }

    @Test
    fun a_daily_form_keeps_no_weekday() {
        val draft = valid.copy(dayOfWeek = 5).toDraft()

        assertNull(draft?.recurrence?.dayOfWeek)
    }

    @Test
    fun a_blank_name_is_rejected() {
        assertRejected(valid.copy(title = "  "), ScheduleFormProblem.Title)
    }

    @Test
    fun a_blank_prompt_is_rejected() {
        assertRejected(valid.copy(prompt = " "), ScheduleFormProblem.Prompt)
    }

    @Test
    fun a_task_may_have_no_project() {
        val form = valid.copy(projectId = "")

        assertNull(form.problem())
        assertEquals("", form.toDraft()?.projectId)
    }

    @Test
    fun a_task_from_a_template_still_needs_a_project() {
        assertRejected(
            valid.copy(projectId = "", templateId = "weekly-cost"),
            ScheduleFormProblem.Project,
        )
        assertNull(valid.copy(templateId = "weekly-cost").problem())
    }

    @Test
    fun a_missing_model_is_rejected() {
        assertRejected(valid.copy(provider = "", modelId = ""), ScheduleFormProblem.Provider)
        assertRejected(valid.copy(modelId = ""), ScheduleFormProblem.Model)
    }

    @Test
    fun an_hour_out_of_range_or_not_a_number_is_rejected() {
        assertRejected(valid.copy(hour = "24"), ScheduleFormProblem.Hour)
        assertRejected(valid.copy(hour = "nine"), ScheduleFormProblem.Hour)
    }

    @Test
    fun a_minute_out_of_range_is_rejected() {
        assertRejected(valid.copy(minute = "60"), ScheduleFormProblem.Minute)
    }

    @Test
    fun a_spend_limit_that_is_not_a_positive_number_is_rejected() {
        assertRejected(valid.copy(maxSpendMinor = "0"), ScheduleFormProblem.Spend)
        assertRejected(valid.copy(maxSpendMinor = "-1"), ScheduleFormProblem.Spend)
        assertRejected(valid.copy(maxSpendMinor = "lots"), ScheduleFormProblem.Spend)
    }

    @Test
    fun a_weekly_day_outside_monday_to_sunday_is_rejected() {
        assertRejected(
            valid.copy(frequency = ScheduleFrequency.Weekly, dayOfWeek = 8),
            ScheduleFormProblem.Day,
        )
    }

    @Test
    fun an_unknown_time_zone_is_rejected() {
        assertRejected(valid.copy(timeZoneId = "Nowhere/Unknown"), ScheduleFormProblem.TimeZone)
    }

    @Test
    fun editing_a_task_from_a_template_keeps_its_template_link() {
        val task = scheduleTask("from-template")
        val fromTemplate = task.copy(draft = task.draft.copy(templateId = "weekly-cost"))
        val gateway =
            FakeScheduleGateway(
                tasks = listOf(fromTemplate),
                projects = listOf(ScheduleProjectChoice("project", "Project")),
                models = listOf(ModelGroup(ProviderView.OPEN_AI, listOf(runnable))),
            )
        val model = ScheduleEditorViewModel(gateway, taskId = "from-template")
        dispatcher.scheduler.advanceUntilIdle()
        model.edit { it.copy(title = "Renamed") }

        model.save { }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals("weekly-cost", gateway.updated?.templateId)
        assertEquals("Renamed", gateway.updated?.title)
    }

    @Test
    fun saving_an_invalid_form_shows_validation_and_writes_nothing() {
        val gateway = FakeScheduleGateway()
        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()
        model.edit { it.copy(title = "") }

        model.save { error("nothing is saved") }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(ScheduleEditorFailure.Validation, model.state.value.failure)
        assertTrue(gateway.calls.none { it == "create" })
    }

    @Test
    fun an_unknown_time_zone_on_save_shows_the_time_zone_error() {
        val gateway = FakeScheduleGateway()
        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()
        model.edit { it.copy(title = "", timeZoneId = "Nowhere/Unknown") }

        model.save { error("nothing is saved") }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(ScheduleEditorFailure.TimeZone, model.state.value.failure)
    }

    @Test
    fun a_new_task_is_created_off_and_never_switched_on() {
        val gateway =
            FakeScheduleGateway(
                projects = listOf(ScheduleProjectChoice("project", "Project")),
                models = listOf(ModelGroup(ProviderView.OPEN_AI, listOf(runnable))),
            )
        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()
        model.edit { valid.copy(title = "Weekly review") }
        var savedId: String? = null

        model.save { savedId = it }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals("Weekly review", gateway.created?.title)
        assertEquals("new-task", savedId)
        assertTrue(gateway.calls.none { it.startsWith("setEnabled") })
    }

    @Test
    fun a_new_task_starts_with_no_project_and_the_first_runnable_model() {
        val gateway =
            FakeScheduleGateway(
                projects = listOf(ScheduleProjectChoice("project", "Project")),
                models =
                    listOf(
                        ModelGroup(ProviderView.ANTHROPIC, listOf(noTools)),
                        ModelGroup(ProviderView.OPEN_AI, listOf(noTools, runnable)),
                    ),
            )

        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()

        val form = model.state.value.form
        assertEquals("", form.projectId)
        assertEquals("OPEN_AI", form.provider)
        assertEquals("model", form.modelId)
    }

    @Test
    fun the_model_sheet_gets_every_group_including_models_that_cannot_run_agents() {
        val groups = listOf(ModelGroup(ProviderView.OPEN_AI, listOf(noTools, runnable)))
        val gateway = FakeScheduleGateway(models = groups)

        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(groups, model.state.value.models)
    }

    @Test
    fun refreshing_the_choices_keeps_the_form() {
        val gateway = FakeScheduleGateway()
        val model = ScheduleEditorViewModel(gateway, taskId = null)
        dispatcher.scheduler.advanceUntilIdle()
        model.edit { it.copy(title = "Keep me") }
        gateway.models = listOf(ModelGroup(ProviderView.OPEN_AI, listOf(runnable)))

        model.refreshChoices()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals("Keep me", model.state.value.form.title)
        assertEquals(1, model.state.value.models.size)
    }

    @Test
    fun the_model_helpers_find_the_form_model_and_skip_unrunnable_ones() {
        val groups =
            listOf(
                ModelGroup(ProviderView.ANTHROPIC, listOf(noTools)),
                ModelGroup(ProviderView.OPEN_AI, listOf(runnable)),
            )

        assertEquals(ModelRef(ProviderView.OPEN_AI, "model"), groups.firstRunnable())
        val chosen = valid.copy(provider = "OPEN_AI")
        assertEquals(ProviderView.OPEN_AI to runnable, groups.findModel(chosen))
        assertNull(groups.findModel(chosen.copy(modelId = "gone")))
        assertEquals(ModelRef(ProviderView.OPEN_AI, "model"), chosen.modelRef())
        assertNull(chosen.copy(modelId = "").modelRef())
        assertNull(emptyList<ModelGroup>().firstRunnable())
    }

    private fun assertRejected(
        form: ScheduleForm,
        problem: ScheduleFormProblem,
    ) {
        assertEquals(problem, form.problem())
        assertNull(form.toDraft())
    }
}
