package app.tether.session.context

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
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
class ContextViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private val report =
        ContextReport(
            window = 200_000L,
            usedTokens = 68_000L,
            percent = 34,
            parts = listOf(ContextPart("Tool definitions", 12_000L)),
        )

    private class FakeContext(
        var report: ContextReport?,
    ) : ContextGateway {
        var calls = 0
        var lastSessionId: String? = null

        override fun breakdown(sessionId: String): ContextReport {
            calls++
            lastSessionId = sessionId
            return report ?: error("context is down")
        }
    }

    private fun viewModel(gateway: ContextGateway): ContextViewModel {
        val vm = ContextViewModel(gateway, sessionId = "s1", io = dispatcher)
        dispatcher.scheduler.advanceUntilIdle()
        return vm
    }

    @Test
    fun the_screen_is_loading_until_the_first_read_finishes() {
        val gateway = FakeContext(report)
        val vm = ContextViewModel(gateway, sessionId = "s1", io = dispatcher)
        assertTrue(vm.state.value.loading)
        assertNull(vm.state.value.report)
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(vm.state.value.loading)
        assertEquals(report, vm.state.value.report)
    }

    @Test
    fun the_read_uses_the_session_id_given_to_the_model() {
        val gateway = FakeContext(report)
        viewModel(gateway)
        assertEquals(1, gateway.calls)
        assertEquals("s1", gateway.lastSessionId)
    }

    @Test
    fun a_session_with_no_tokens_is_empty() {
        val vm = viewModel(FakeContext(report.copy(usedTokens = 0L, percent = 0)))
        assertTrue(
            vm.state.value.report
                ?.usedTokens == 0L,
        )
        assertFalse(vm.state.value.failed)
    }

    @Test
    fun a_failed_read_shows_the_failure_and_retry_reads_again() {
        val gateway = FakeContext(null)
        val vm = viewModel(gateway)
        assertTrue(vm.state.value.failed)
        assertFalse(vm.state.value.loading)
        assertNull(vm.state.value.report)

        gateway.report = report
        vm.retry()
        assertTrue(vm.state.value.loading)
        assertFalse(vm.state.value.failed)
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals(report, vm.state.value.report)
        assertEquals(2, gateway.calls)
    }
}
