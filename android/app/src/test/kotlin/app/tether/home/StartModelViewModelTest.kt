package app.tether.home

import app.tether.core.generated.ProviderView
import app.tether.providers.FakeProviderGateway
import app.tether.session.FakeSessionSettingsGateway
import app.tether.session.ModelChoice
import app.tether.session.ModelRef
import app.tether.session.filterModelGroups
import app.tether.settings.DefaultModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class StartModelViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val settings = FakeSessionSettingsGateway()
    private val providers = FakeProviderGateway()
    private val sonnet =
        ModelChoice("sonnet", "Sonnet 5.5", 200_000, 3_000_000, 15_000_000, true, false, true)
    private val haiku = ModelChoice("haiku", "Haiku 5.5", 200_000, null, null, true, false, false)
    private val chatOnly =
        ModelChoice("chat-only", "Chat only", null, null, null, false, null, null)
    private val chosen = mutableListOf<DefaultModel>()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.start(current: DefaultModel? = null): StartModelViewModel {
        val vm =
            StartModelViewModel(
                settings = settings,
                providers = providers,
                current = current,
                onChosen = { chosen += it },
                io = dispatcher,
            )
        advanceUntilIdle()
        return vm
    }

    @Test
    fun lists_only_providers_with_a_saved_key() =
        runTest(dispatcher) {
            providers.keys[ProviderView.ANTHROPIC] = "key"
            settings.modelsByProvider[ProviderView.ANTHROPIC] = listOf(sonnet)
            settings.modelsByProvider[ProviderView.OPEN_AI] = listOf(haiku)
            val state = start().state.value
            assertFalse(state.loading)
            assertEquals(listOf(ProviderView.ANTHROPIC), state.groups.map { it.provider })
            assertEquals(listOf(sonnet), state.groups.single().models)
            assertNull(state.failure)
        }

    @Test
    fun a_model_that_cannot_run_agents_is_ignored() =
        runTest(dispatcher) {
            providers.keys[ProviderView.OPEN_AI] = "key"
            settings.modelsByProvider[ProviderView.OPEN_AI] = listOf(chatOnly)
            val vm = start()
            vm.choose(ProviderView.OPEN_AI, chatOnly)
            advanceUntilIdle()
            assertTrue(chosen.isEmpty())
            assertNull(vm.state.value.current)
        }

    @Test
    fun a_choice_reports_the_pick_and_marks_it_current() =
        runTest(dispatcher) {
            providers.keys[ProviderView.ANTHROPIC] = "key"
            settings.modelsByProvider[ProviderView.ANTHROPIC] = listOf(sonnet, haiku)
            val vm = start()
            vm.choose(ProviderView.ANTHROPIC, haiku)
            advanceUntilIdle()
            assertEquals(listOf(DefaultModel(ProviderView.ANTHROPIC, "haiku")), chosen)
            assertEquals(ModelRef(ProviderView.ANTHROPIC, "haiku"), vm.state.value.current)
            assertTrue(settings.calls.none { it.startsWith("setModel") })
        }

    @Test
    fun the_query_filters_the_models_through_onQueryChange() =
        runTest(dispatcher) {
            providers.keys[ProviderView.ANTHROPIC] = "key"
            settings.modelsByProvider[ProviderView.ANTHROPIC] = listOf(sonnet, haiku)
            val vm = start()
            vm.onQueryChange("HAIKU")
            advanceUntilIdle()
            val state = vm.state.value
            assertEquals("HAIKU", state.query)
            val visible = filterModelGroups(state.groups, state.query)
            assertEquals(listOf(haiku), visible.single().models)
        }
}
