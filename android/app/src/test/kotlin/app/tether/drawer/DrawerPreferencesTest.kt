package app.tether.drawer

import app.tether.core.generated.DrawerRuntimeException
import app.tether.core.generated.DrawerRuntimeInterface
import app.tether.core.generated.DrawerVisibilityView
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import org.junit.Assert.assertEquals
import org.junit.Test

/** The saved drawer choice, in memory. [failWrites] makes every save throw. */
private class FakeDrawerStore(
    var saved: DrawerVisibilityView = visibilityWith(on = true),
    var failWrites: Boolean = false,
) : DrawerRuntimeInterface {
    var writes = 0

    override fun visibility(): DrawerVisibilityView = saved

    override fun setVisibility(value: DrawerVisibilityView): DrawerVisibilityView {
        if (failWrites) throw DrawerRuntimeException.Unavailable()
        writes++
        saved = value
        return value
    }

    override fun restoreDefaults(): DrawerVisibilityView = visibilityWith(on = true)
}

private fun visibilityWith(on: Boolean): DrawerVisibilityView =
    DrawerVisibilityView(
        projects = on,
        attention = on,
        cost = on,
        runs = on,
        artifacts = on,
        schedules = on,
        skills = on,
        sessions = on,
    )

@OptIn(ExperimentalCoroutinesApi::class)
class DrawerPreferencesTest {
    private val dispatcher = StandardTestDispatcher()
    private val scope = TestScope(dispatcher)

    private fun preferences(
        store: FakeDrawerStore,
        onFailure: () -> Unit = {},
    ): DrawerPreferences =
        DrawerPreferences(
            runtime = lazy { store },
            scope = scope,
            io = dispatcher,
            onFailure = onFailure,
        ).also { dispatcher.scheduler.advanceUntilIdle() }

    @Test
    fun every_optional_item_is_on_when_nothing_is_saved() {
        val preferences = preferences(FakeDrawerStore())

        assertEquals(visibilityWith(on = true), preferences.visibility.value)
    }

    @Test
    fun hiding_every_optional_item_is_saved_and_read_back_by_a_new_instance() {
        val store = FakeDrawerStore()
        preferences(store).update { visibilityWith(on = false) }
        dispatcher.scheduler.advanceUntilIdle()

        val reopened = preferences(store)

        assertEquals(visibilityWith(on = false), store.saved)
        assertEquals(visibilityWith(on = false), reopened.visibility.value)
    }

    @Test
    fun restoring_defaults_brings_every_optional_item_back() {
        val store = FakeDrawerStore(saved = visibilityWith(on = false))
        val preferences = preferences(store)

        preferences.restoreDefaults()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(visibilityWith(on = true), preferences.visibility.value)
        assertEquals(visibilityWith(on = true), store.saved)
    }

    @Test
    fun a_failed_save_puts_back_the_last_saved_choice_and_reports_it() {
        val store = FakeDrawerStore(failWrites = true)
        var failures = 0
        val preferences = preferences(store) { failures++ }

        preferences.update { visibilityWith(on = false) }
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(visibilityWith(on = true), preferences.visibility.value)
        assertEquals(1, failures)
        assertEquals(0, store.writes)
    }
}
