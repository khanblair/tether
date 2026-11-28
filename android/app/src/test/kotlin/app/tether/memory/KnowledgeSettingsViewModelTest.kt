package app.tether.memory

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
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

/** A settings gateway that keeps the switches in memory and can refuse every change. */
private class FakeKnowledgeGateway(
    var settings: KnowledgeSettings =
        KnowledgeSettings(skills = false, memory = false, vault = false),
    var refuseChanges: Boolean = false,
) : KnowledgeSettingsGateway {
    override fun get(): KnowledgeSettings = settings

    override fun set(
        kind: KnowledgeKind,
        enabled: Boolean,
    ) {
        if (refuseChanges) throw AreaFailure(AreaProblem.Unavailable)
        settings = settings.with(kind, enabled)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class KnowledgeSettingsViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun loads_the_switches_from_the_gateway() =
        runTest(dispatcher) {
            val gateway =
                FakeKnowledgeGateway(KnowledgeSettings(skills = true, memory = false, vault = true))
            val vm = KnowledgeSettingsViewModel(gateway, dispatcher)
            advanceUntilIdle()
            val state = vm.state.value
            assertFalse(state.loading)
            assertEquals(
                KnowledgeSettings(skills = true, memory = false, vault = true),
                state.settings,
            )
            assertNull(state.problem)
        }

    @Test
    fun a_toggle_saves_the_new_value() =
        runTest(dispatcher) {
            val gateway = FakeKnowledgeGateway()
            val vm = KnowledgeSettingsViewModel(gateway, dispatcher)
            advanceUntilIdle()
            vm.toggle(KnowledgeKind.Vault, true)
            advanceUntilIdle()
            assertTrue(vm.state.value.settings.vault)
            assertTrue(gateway.settings.vault)
            assertFalse(gateway.settings.memory)
        }

    @Test
    fun a_refused_toggle_puts_the_switch_back_and_sets_the_problem() =
        runTest(dispatcher) {
            val gateway = FakeKnowledgeGateway(refuseChanges = true)
            val vm = KnowledgeSettingsViewModel(gateway, dispatcher)
            advanceUntilIdle()
            vm.toggle(KnowledgeKind.Memory, true)
            advanceUntilIdle()
            assertFalse(vm.state.value.settings.memory)
            assertEquals(AreaProblem.Unavailable, vm.state.value.problem)
            assertFalse(gateway.settings.memory)
        }

    @Test
    fun a_failed_load_sets_the_problem_and_stops_loading() =
        runTest(dispatcher) {
            val gateway =
                object : KnowledgeSettingsGateway {
                    override fun get(): KnowledgeSettings =
                        throw AreaFailure(AreaProblem.Unavailable)

                    override fun set(
                        kind: KnowledgeKind,
                        enabled: Boolean,
                    ) = Unit
                }
            val vm = KnowledgeSettingsViewModel(gateway, dispatcher)
            advanceUntilIdle()
            assertFalse(vm.state.value.loading)
            assertEquals(AreaProblem.Unavailable, vm.state.value.problem)
        }
}
