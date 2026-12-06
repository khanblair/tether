package app.tether.connectorplatform

import app.tether.settings.connectors.ConnectorFailure
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One thing a chat asked the app to do. The core already sent any help text or reply. */
internal sealed interface ConnectorAction {
    /** Start a session in [project] (a number or a name) and send [task]. */
    data class StartTask(
        val chatId: String,
        val project: String,
        val task: String,
    ) : ConnectorAction

    /** The person tapped Approve. [token] is the one-time button token. */
    data class Approve(
        val token: String,
    ) : ConnectorAction

    /** The person tapped Deny. */
    data class Deny(
        val token: String,
    ) : ConnectorAction

    /** Stop the session this chat started last. */
    data class Stop(
        val chatId: String,
    ) : ConnectorAction

    /** Reply with the project list. */
    data class ListProjects(
        val chatId: String,
    ) : ConnectorAction

    /** Reply with running sessions and pending approvals. */
    data class Status(
        val chatId: String,
    ) : ConnectorAction

    /** A chat just paired. */
    data class Paired(
        val chatId: String,
    ) : ConnectorAction
}

/** The answer of one poll. */
internal sealed interface ConnectorPoll {
    /** Actions to run, then a pause of [retryInMs] before the next poll (0 means none). */
    data class Batch(
        val actions: List<ConnectorAction>,
        val retryInMs: Long,
    ) : ConnectorPoll

    /** Polling stopped for good until the person acts, for example a rejected token. */
    data class Stopped(
        val failure: ConnectorFailure,
    ) : ConnectorPoll
}

/** What the loop needs from the core. Every call blocks. */
internal interface ConnectorPort {
    /** Clears an earlier stop so polling can run. */
    fun startPolling()

    /** Waits up to [waitMs] for chat events. */
    fun pollOnce(waitMs: Long): ConnectorPoll

    /** Makes a blocked [pollOnce] return at once. */
    fun cancelPoll()
}

/** Why the loop ended without being cancelled. */
internal data class LoopStopped(
    val failure: ConnectorFailure,
)

/**
 * Polls the core and runs what the chats ask, until it is cancelled or the core says polling
 * cannot go on. One failed action never ends the loop. The core owns the back-off: it returns the
 * pause to take after a failed poll.
 */
internal class ConnectorLoop(
    private val port: ConnectorPort,
    private val onAction: suspend (ConnectorAction) -> Unit,
    private val onActionFailed: (ConnectorAction, Exception) -> Unit = { _, _ -> },
    private val pause: suspend (Long) -> Unit = { delay(it) },
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    /** Runs until cancelled (it throws [CancellationException]) or stopped for good. */
    suspend fun run(): LoopStopped {
        withContext(io) { port.startPolling() }
        while (true) {
            currentCoroutineContext().ensureActive()
            when (val poll = pollCancellably()) {
                is ConnectorPoll.Stopped -> return LoopStopped(poll.failure)
                is ConnectorPoll.Batch -> {
                    poll.actions.forEach { action -> runAction(action) }
                    if (poll.retryInMs > 0) pause(poll.retryInMs)
                }
            }
        }
    }

    /** Polls once. If the caller is cancelled while the poll blocks, the core poll is cancelled. */
    private suspend fun pollCancellably(): ConnectorPoll =
        coroutineScope {
            var finished = false
            val watcher =
                launch {
                    try {
                        awaitCancellation()
                    } finally {
                        if (!finished) port.cancelPoll()
                    }
                }
            try {
                withContext(io) { port.pollOnce(WAIT_MS) }
            } finally {
                finished = true
                watcher.cancel()
            }
        }

    @Suppress("TooGenericExceptionCaught")
    private suspend fun runAction(action: ConnectorAction) {
        try {
            onAction(action)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            onActionFailed(action, error)
        }
    }

    companion object {
        /** How long one poll waits for events. The core caps it at 50 seconds. */
        const val WAIT_MS = 30_000L
    }
}
