package app.tether.session.tools

import app.tether.session.FakeSessionGateway
import app.tether.session.FullToolOutput
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class FullOutputViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeSessionGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun a_blob_loads_once_and_shows_the_capped_text() {
        gateway.fullOutput = FullToolOutput(text = "all of it", truncated = true)
        val vm = FullOutputViewModel("session-1", gateway, io = dispatcher)

        vm.load("blob-1")
        vm.load("blob-1")
        dispatcher.scheduler.runCurrent()

        assertEquals(listOf("session-1" to "blob-1"), gateway.fullOutputRequests)
        assertEquals(
            FullOutputState.Loaded(text = "all of it", truncated = true),
            vm.states.value["blob-1"],
        )
    }

    @Test
    fun a_failed_load_is_marked_failed() {
        gateway.fullOutputError = IllegalStateException("core down")
        val vm = FullOutputViewModel("session-1", gateway, io = dispatcher)

        vm.load("blob-2")
        dispatcher.scheduler.runCurrent()

        assertEquals(FullOutputState.Failed, vm.states.value["blob-2"])
    }
}
