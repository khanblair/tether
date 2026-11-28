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
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class VaultLintViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun lint_maps_the_orphans_the_unresolved_links_and_the_invalid_notes() =
        runTest(dispatcher) {
            val lint =
                VaultLint(
                    orphans = listOf("old-deploy.md"),
                    unresolved = listOf(UnresolvedLink(from = "auth.md", target = "Missing")),
                    invalid = listOf(InvalidNote(path = "broken.md", reason = "No description")),
                )
            val vm = VaultLintViewModel(FakeVaultGateway(lintResult = lint), dispatcher)
            advanceUntilIdle()
            assertEquals(listOf("old-deploy.md"), vm.state.value.orphans)
            assertEquals(lint.unresolved, vm.state.value.unresolved)
            assertEquals(lint.invalid, vm.state.value.invalid)
            assertFalse(vm.state.value.loading)
        }

    @Test
    fun a_vault_with_no_problems_has_three_empty_groups() =
        runTest(dispatcher) {
            val vm = VaultLintViewModel(FakeVaultGateway(), dispatcher)
            advanceUntilIdle()
            assertEquals(emptyList<String>(), vm.state.value.orphans)
            assertEquals(emptyList<UnresolvedLink>(), vm.state.value.unresolved)
            assertEquals(emptyList<InvalidNote>(), vm.state.value.invalid)
        }

    @Test
    fun a_failed_lint_shows_the_problem() =
        runTest(dispatcher) {
            val gateway = FakeVaultGateway()
            gateway.failure = AreaFailure(AreaProblem.Unavailable)
            val vm = VaultLintViewModel(gateway, dispatcher)
            advanceUntilIdle()
            assertEquals(AreaProblem.Unavailable, vm.state.value.problem)
        }
}
