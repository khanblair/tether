package app.tether.connectorplatform

import app.tether.settings.connectors.ConnectorFailure
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@OptIn(ExperimentalCoroutinesApi::class)
class ConnectorLoopTest {
    private class FakePort(
        private val polls: MutableList<ConnectorPoll>,
    ) : ConnectorPort {
        var started = 0
        var cancelled = 0
        val waits = mutableListOf<Long>()
        val release = CountDownLatch(1)
        val entered = CountDownLatch(1)
        var blockAtEnd = false

        override fun startPolling() {
            started++
        }

        override fun pollOnce(waitMs: Long): ConnectorPoll {
            waits += waitMs
            if (polls.isNotEmpty()) return polls.removeAt(0)
            check(blockAtEnd) { "unexpected extra poll" }
            entered.countDown()
            release.await(TIMEOUT_S, TimeUnit.SECONDS)
            return ConnectorPoll.Batch(emptyList(), 0)
        }

        override fun cancelPoll() {
            cancelled++
            release.countDown()
        }
    }

    private fun loop(
        port: ConnectorPort,
        seen: MutableList<ConnectorAction> = mutableListOf(),
        failed: MutableList<ConnectorAction> = mutableListOf(),
        pauses: MutableList<Long> = mutableListOf(),
        onAction: suspend (ConnectorAction) -> Unit = { seen += it },
        dispatcher: CoroutineDispatcher,
    ) = ConnectorLoop(
        port = port,
        onAction = onAction,
        onActionFailed = { action, _ -> failed += action },
        pause = { pauses += it },
        io = dispatcher,
    )

    @Test
    fun `runs each action in order and stops when the core says polling cannot go on`() =
        runTest {
            val dispatcher = StandardTestDispatcher(testScheduler)
            val port =
                FakePort(
                    mutableListOf(
                        ConnectorPoll.Batch(
                            listOf(ConnectorAction.Paired("1"), ConnectorAction.Stop("1")),
                            0,
                        ),
                        ConnectorPoll.Stopped(ConnectorFailure.Conflict),
                    ),
                )
            val seen = mutableListOf<ConnectorAction>()

            val result = async { loop(port, seen, dispatcher = dispatcher).run() }
            advanceUntilIdle()

            assertEquals(LoopStopped(ConnectorFailure.Conflict), result.await())
            assertEquals(listOf(ConnectorAction.Paired("1"), ConnectorAction.Stop("1")), seen)
            assertEquals(1, port.started)
            assertEquals(listOf(ConnectorLoop.WAIT_MS, ConnectorLoop.WAIT_MS), port.waits)
        }

    @Test
    fun `pauses for the time the core returns before the next poll`() =
        runTest {
            val dispatcher = StandardTestDispatcher(testScheduler)
            val port =
                FakePort(
                    mutableListOf(
                        ConnectorPoll.Batch(emptyList(), 4_000),
                        ConnectorPoll.Batch(emptyList(), 0),
                        ConnectorPoll.Stopped(ConnectorFailure.BadToken),
                    ),
                )
            val pauses = mutableListOf<Long>()

            val result = async { loop(port, pauses = pauses, dispatcher = dispatcher).run() }
            advanceUntilIdle()

            assertEquals(LoopStopped(ConnectorFailure.BadToken), result.await())
            assertEquals(listOf(4_000L), pauses)
        }

    @Test
    fun `one failed action does not stop the loop or skip the next action`() =
        runTest {
            val dispatcher = StandardTestDispatcher(testScheduler)
            val port =
                FakePort(
                    mutableListOf(
                        ConnectorPoll.Batch(
                            listOf(ConnectorAction.Stop("1"), ConnectorAction.Status("1")),
                            0,
                        ),
                        ConnectorPoll.Stopped(ConnectorFailure.Unknown),
                    ),
                )
            val seen = mutableListOf<ConnectorAction>()
            val failed = mutableListOf<ConnectorAction>()

            val result =
                async {
                    loop(
                        port,
                        seen,
                        failed,
                        onAction = { action ->
                            if (action is ConnectorAction.Stop) error("boom")
                            seen += action
                        },
                        dispatcher = dispatcher,
                    ).run()
                }
            advanceUntilIdle()
            result.await()

            assertEquals(listOf<ConnectorAction>(ConnectorAction.Status("1")), seen)
            assertEquals(listOf<ConnectorAction>(ConnectorAction.Stop("1")), failed)
        }

    @Test
    fun `cancelling the loop cancels a blocked core poll`() =
        runTest {
            val port = FakePort(mutableListOf()).apply { blockAtEnd = true }

            val job = launch(Dispatchers.Default) { loop(port, dispatcher = Dispatchers.IO).run() }
            val entered =
                withContext(Dispatchers.IO) { port.entered.await(TIMEOUT_S, TimeUnit.SECONDS) }
            assertTrue(entered)
            job.cancel()
            job.join()

            assertEquals(1, port.cancelled)
        }

    @Test
    fun `a finished poll does not cancel the core poll`() =
        runTest {
            val dispatcher = StandardTestDispatcher(testScheduler)
            val port =
                FakePort(
                    mutableListOf(
                        ConnectorPoll.Batch(emptyList(), 0),
                        ConnectorPoll.Stopped(ConnectorFailure.Unknown),
                    ),
                )

            val result = async { loop(port, dispatcher = dispatcher).run() }
            advanceUntilIdle()
            result.await()

            assertEquals(0, port.cancelled)
        }

    private companion object {
        const val TIMEOUT_S = 5L
    }
}
