package app.tether.settings.mcp

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlinx.coroutines.withTimeout
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class McpSignInViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()
    private val serverId = "docs-search"
    private val authorizeUrl = "https://login.example.test/authorize"

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun model() = McpSignInViewModel(gateway, dispatcher)

    /**
     * Collects [flow] into a list. The collector is unconfined, so it sees each event at once.
     * A collector on the standard dispatcher would be background work, and advanceUntilIdle
     * does not wait for it.
     */
    private fun <T> TestScope.collectInto(flow: Flow<T>): MutableList<T> {
        val seen = mutableListOf<T>()
        val unconfined = UnconfinedTestDispatcher(testScheduler)
        backgroundScope.launch(unconfined) { flow.collect { seen += it } }
        return seen
    }

    @Test
    fun a_finished_sign_in_returns_to_idle_and_emits_finished() =
        runTest(dispatcher) {
            val vm = model()
            val urls = collectInto(vm.openUrl)
            val finished = collectInto(vm.finished)
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(listOf(authorizeUrl), urls)
            assertEquals(listOf("sign-in-1"), gateway.signInWaits)
            assertEquals(McpSignInState(), vm.state.value)
            assertEquals(1, finished.size)
        }

    @Test
    fun a_failed_begin_shows_the_problem_and_does_not_wait() =
        runTest(dispatcher) {
            gateway.signInBeginFailure = McpFailure(McpProblem.SignInFailed)
            val vm = model()
            val finished = collectInto(vm.finished)
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(McpSignInPhase.Failed, vm.state.value.phase)
            assertEquals(McpProblem.SignInFailed, vm.state.value.problem)
            assertTrue(gateway.signInWaits.isEmpty())
            assertTrue(finished.isEmpty())
        }

    @Test
    fun a_failed_wait_shows_the_problem() =
        runTest(dispatcher) {
            gateway.signInWaitFailure = McpFailure(McpProblem.SignInTimedOut)
            val vm = model()
            val finished = collectInto(vm.finished)
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(McpSignInPhase.Failed, vm.state.value.phase)
            assertEquals(McpProblem.SignInTimedOut, vm.state.value.problem)
            assertTrue(finished.isEmpty())
        }

    @Test
    fun a_client_id_request_waits_for_the_pasted_id_and_then_continues() =
        runTest(dispatcher) {
            gateway.signInStart = McpSignInStart.NeedsClientId("login.example.test")
            val vm = model()
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(
                McpSignInState(McpSignInPhase.NeedsClientId, clientIdHost = "login.example.test"),
                vm.state.value,
            )
            assertTrue(gateway.signInWaits.isEmpty())

            gateway.signInStart = McpSignInStart.Ready("sign-in-2", authorizeUrl)
            vm.submitClientId(serverId, "  client-123  ", "secret-456")
            advanceUntilIdle()
            // The fake does not keep the secret, so only the id and the server are checked here.
            assertEquals(SignInBeginRequest(serverId, "client-123"), gateway.signInBegins.last())
            assertEquals(listOf("sign-in-2"), gateway.signInWaits)
            assertEquals(McpSignInState(), vm.state.value)
        }

    @Test
    fun a_blank_client_id_is_ignored() =
        runTest(dispatcher) {
            gateway.signInStart = McpSignInStart.NeedsClientId("login.example.test")
            val vm = model()
            vm.start(serverId)
            advanceUntilIdle()
            vm.submitClientId(serverId, "   ", "secret-456")
            advanceUntilIdle()
            assertEquals(McpSignInPhase.NeedsClientId, vm.state.value.phase)
            assertEquals(1, gateway.signInBegins.size)
        }

    @Test
    fun a_failure_is_dismissed_back_to_idle() =
        runTest(dispatcher) {
            gateway.signInBeginFailure = McpFailure(McpProblem.SignInDenied)
            val vm = model()
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(McpProblem.SignInDenied, vm.state.value.problem)
            vm.dismissProblem()
            assertEquals(McpSignInState(), vm.state.value)
        }

    @Test
    fun a_second_start_is_ignored_while_starting() =
        runTest(dispatcher) {
            val vm = model()
            vm.start(serverId)
            assertEquals(McpSignInPhase.Starting, vm.state.value.phase)
            vm.start(serverId)
            advanceUntilIdle()
            assertEquals(1, gateway.signInBegins.size)
        }

    @Test
    fun sign_out_removes_the_tokens_and_emits_finished() =
        runTest(dispatcher) {
            val vm = model()
            val finished = collectInto(vm.finished)
            vm.signOut(serverId)
            advanceUntilIdle()
            assertEquals(listOf(serverId), gateway.signOuts)
            assertEquals(1, finished.size)
            assertEquals(McpSignInState(), vm.state.value)
        }

    @Test
    fun a_failed_sign_out_shows_the_problem() =
        runTest(dispatcher) {
            gateway.failNext = McpFailure(McpProblem.Unavailable)
            val vm = model()
            val finished = collectInto(vm.finished)
            vm.signOut(serverId)
            advanceUntilIdle()
            assertEquals(McpSignInPhase.Failed, vm.state.value.phase)
            assertEquals(McpProblem.Unavailable, vm.state.value.problem)
            assertTrue(finished.isEmpty())
        }

    /*
     * The tests below block a wait, so they run on real threads. A blocked fake wait on the
     * test thread would never return. The main dispatcher is unconfined so state changes apply
     * at once.
     */

    private fun blocking(block: suspend (McpSignInViewModel) -> Unit) =
        runBlocking {
            Dispatchers.setMain(UnconfinedTestDispatcher())
            val vm = McpSignInViewModel(gateway, Dispatchers.IO)
            try {
                block(vm)
            } finally {
                gateway.waitGate.release()
                // Let every call the model started end, so none leaks into the next test.
                val scopeJob = vm.viewModelScope.coroutineContext[Job]
                val jobs = scopeJob?.children?.toList().orEmpty()
                withTimeout(5_000) { jobs.forEach { it.join() } }
            }
        }

    private suspend fun awaitPhase(
        vm: McpSignInViewModel,
        phase: McpSignInPhase,
    ) {
        withTimeout(5_000) { vm.state.first { it.phase == phase } }
    }

    @Test
    fun start_opens_the_browser_and_waits_and_ignores_a_start_while_waiting() =
        blocking { vm ->
            gateway.blockSignInWait = true
            vm.start(serverId)
            awaitPhase(vm, McpSignInPhase.WaitingForBrowser)
            assertEquals(authorizeUrl, withTimeout(5_000) { vm.openUrl.first() })
            assertEquals(listOf("sign-in-1"), gateway.signInWaits)

            vm.start(serverId)
            assertEquals(1, gateway.signInBegins.size)
            vm.cancel()
        }

    @Test
    fun cancel_while_waiting_goes_idle_and_hides_the_cancelled_wait_failure() =
        blocking { vm ->
            gateway.blockSignInWait = true
            vm.start(serverId)
            awaitPhase(vm, McpSignInPhase.WaitingForBrowser)

            vm.cancel()
            assertEquals(McpSignInState(), vm.state.value)

            withTimeout(5_000) {
                while (gateway.signInCancels.isEmpty()) delay(10)
            }
            // Give the blocked wait time to end with its cancel failure. It must not show.
            delay(200)
            assertEquals(listOf("sign-in-1"), gateway.signInCancels)
            assertEquals(McpSignInState(), vm.state.value)
        }
}
