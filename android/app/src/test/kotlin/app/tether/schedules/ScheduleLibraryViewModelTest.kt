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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ScheduleLibraryViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun openLibrary(gateway: FakeScheduleGateway): ScheduleLibraryViewModel {
        val model = ScheduleLibraryViewModel(gateway)
        dispatcher.scheduler.advanceUntilIdle()
        return model
    }

    @Test
    fun yours_and_templates_load_when_the_screen_opens() {
        val gateway =
            FakeScheduleGateway(
                tasks = listOf(scheduleTask("alpha"), scheduleTask("beta")),
                templates =
                    listOf(
                        ScheduleTemplate("weekly", 1, "Weekly review", "Summarize", "GitHub"),
                    ),
            )

        val model = openLibrary(gateway)
        val state = model.state.value
        model.setTab(ScheduleListTab.Templates)

        assertFalse(state.loading)
        assertNull(state.failure)
        assertEquals(listOf("alpha", "beta"), state.tasks.map { it.id })
        assertEquals(listOf("weekly"), state.templates.map { it.id })
        assertEquals(ScheduleListTab.Templates, model.state.value.tab)
    }

    @Test
    fun search_narrows_the_list_and_sort_orders_it() {
        val gateway =
            FakeScheduleGateway(
                tasks =
                    listOf(
                        scheduleTask("c", title = "Gamma", nextRunAtMillis = 100L),
                        scheduleTask("a", title = "alpha", nextRunAtMillis = 300L),
                        scheduleTask("b", title = "Beta", nextRunAtMillis = 200L),
                    ),
            )
        val model = openLibrary(gateway)

        assertEquals(listOf("c", "b", "a"), visibleTasks(model.state.value).map { it.id })
        model.setSort(ScheduleListSort.Title)
        assertEquals(listOf("a", "b", "c"), visibleTasks(model.state.value).map { it.id })
        model.setQuery("BETA")
        assertEquals(listOf("b"), visibleTasks(model.state.value).map { it.id })
    }

    @Test
    fun the_enable_switch_calls_the_gateway_and_shows_the_new_state() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha", enabled = false)))
        val model = openLibrary(gateway)

        model.setEnabled("alpha", true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(
            listOf("setEnabled:alpha"),
            gateway.calls.filter { it.startsWith("setEnabled") },
        )
        assertTrue(
            model.state.value.tasks
                .single()
                .enabled,
        )
        assertNull(model.state.value.busyId)
    }

    @Test
    fun a_template_copy_joins_yours_as_an_off_draft_and_is_never_switched_on() {
        val gateway = FakeScheduleGateway(templateTask = scheduleTask("copy", enabled = false))
        val model = openLibrary(gateway)
        var opened: String? = null

        model.createFromTemplate("weekly") { opened = it }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(
            listOf("createFromTemplate:weekly"),
            gateway.calls.filter { it.startsWith("create") },
        )
        assertTrue(gateway.calls.none { it.startsWith("setEnabled") })
        assertEquals(
            listOf("copy"),
            model.state.value.tasks
                .map { it.id },
        )
        assertFalse(
            model.state.value.tasks
                .single()
                .enabled,
        )
        assertEquals(ScheduleListTab.Yours, model.state.value.tab)
        assertEquals("copy", opened)
    }

    @Test
    fun a_missing_requirement_on_enable_names_it() {
        val gateway = FakeScheduleGateway(tasks = listOf(scheduleTask("alpha", enabled = false)))
        val model = openLibrary(gateway)
        gateway.failure = MissingScheduleRequirement(ScheduleRequirement.Project)

        model.setEnabled("alpha", true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(ScheduleFailure.Action, model.state.value.failure)
        assertEquals(ScheduleRequirement.Project, model.state.value.missingRequirement)
        assertFalse(
            model.state.value.tasks
                .single()
                .enabled,
        )
    }

    @Test
    fun a_failed_load_shows_the_load_error() {
        val gateway = FakeScheduleGateway(failure = IllegalStateException("core unavailable"))

        val model = openLibrary(gateway)

        assertEquals(ScheduleFailure.Load, model.state.value.failure)
        assertFalse(model.state.value.loading)
    }
}
