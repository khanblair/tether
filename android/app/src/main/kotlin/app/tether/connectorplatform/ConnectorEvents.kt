package app.tether.connectorplatform

import app.tether.core.generated.CoreEventView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch

/** What the chat message about a session needs: the title and the end of the last reply. */
internal data class SessionBrief(
    val title: String,
    val lastReply: String,
)

/** How a turn ended. */
internal enum class TurnEnd { Finished, Failed, Interrupted }

/** The session events a chat connector cares about. [brief] reads the session lazily. */
internal interface ConnectorEvents {
    fun approvalRequired(
        sessionId: String,
        toolCallId: String,
        tool: String,
        target: String,
        brief: () -> SessionBrief,
    )

    fun turnEnded(
        sessionId: String,
        end: TurnEnd,
        reason: String?,
        brief: () -> SessionBrief,
    )

    fun toolStarted(
        sessionId: String,
        toolCallId: String,
    )

    fun toolFinished(
        sessionId: String,
        toolCallId: String,
    )
}

/**
 * Receives every session's core events from [app.tether.session.SessionConnection] and hands the
 * ones a chat needs to the attached [ConnectorEvents]. With nothing attached it does nothing.
 */
internal object ConnectorRelay {
    @Volatile
    var events: ConnectorEvents? = null

    /** Called from the core's event thread. It must return quickly: [events] queues the work. */
    fun onEvent(
        event: CoreEventView,
        brief: () -> SessionBrief,
    ) {
        val sink = events ?: return
        when (event) {
            is CoreEventView.ApprovalRequired ->
                sink.approvalRequired(
                    event.sessionId,
                    event.toolCallId,
                    event.tool,
                    event.target,
                    brief,
                )
            is CoreEventView.TurnFinished ->
                sink.turnEnded(
                    event.sessionId,
                    TurnEnd.Finished,
                    null,
                    brief,
                )
            is CoreEventView.TurnFailed ->
                sink.turnEnded(event.sessionId, TurnEnd.Failed, event.error.message, brief)
            is CoreEventView.TurnInterrupted ->
                sink.turnEnded(event.sessionId, TurnEnd.Interrupted, null, brief)
            is CoreEventView.ToolStarted -> sink.toolStarted(event.sessionId, event.toolCallId)
            is CoreEventView.ToolFinished -> sink.toolFinished(event.sessionId, event.toolCallId)
            else -> Unit
        }
    }
}

/** What the core runtime can announce to the paired chats. Every call blocks. */
internal interface ConnectorAnnouncer {
    fun announceApproval(
        sessionTitle: String,
        tool: String,
        target: String,
        sessionId: String,
        toolCallId: String,
    )

    fun announceResult(
        sessionTitle: String,
        status: String,
        lastReply: String,
    )

    fun answeredInApp(
        sessionId: String,
        toolCallId: String,
        approved: Boolean,
    )

    fun expireSessionApprovals(sessionId: String)
}

/** The words a chat sees for how a turn ended. They live in `strings.xml`. */
internal interface ConnectorEventTexts {
    fun result(
        end: TurnEnd,
        reason: String?,
    ): String
}

/** The cut of the last reply that goes to a chat, in characters. The core cuts again. */
internal const val RESULT_REPLY_CHARS = 500

/**
 * Turns session events into chat announcements. The core events arrive on its own thread, so each
 * call is queued and a single worker runs them in order, off that thread.
 */
internal class QueuedConnectorEvents(
    scope: CoroutineScope,
    private val announcer: ConnectorAnnouncer,
    private val texts: ConnectorEventTexts,
    private val onTurnEnded: (String) -> Unit = {},
    private val onFailure: (Exception) -> Unit = {},
) : ConnectorEvents {
    private val queue = Channel<() -> Unit>(Channel.UNLIMITED)

    init {
        scope.launch {
            for (task in queue) {
                @Suppress("TooGenericExceptionCaught")
                try {
                    task()
                } catch (error: Exception) {
                    onFailure(error)
                }
            }
        }
    }

    /** Stops accepting events. Tasks already queued still run. */
    fun close() {
        queue.close()
    }

    override fun approvalRequired(
        sessionId: String,
        toolCallId: String,
        tool: String,
        target: String,
        brief: () -> SessionBrief,
    ) = post {
        announcer.announceApproval(brief().title, tool, target, sessionId, toolCallId)
    }

    override fun turnEnded(
        sessionId: String,
        end: TurnEnd,
        reason: String?,
        brief: () -> SessionBrief,
    ) = post {
        val session = brief()
        announcer.announceResult(
            session.title,
            texts.result(end, reason),
            session.lastReply.take(RESULT_REPLY_CHARS),
        )
        announcer.expireSessionApprovals(sessionId)
        onTurnEnded(sessionId)
    }

    override fun toolStarted(
        sessionId: String,
        toolCallId: String,
    ) = post { announcer.answeredInApp(sessionId, toolCallId, approved = true) }

    override fun toolFinished(
        sessionId: String,
        toolCallId: String,
    ) = post { announcer.answeredInApp(sessionId, toolCallId, approved = false) }

    private fun post(task: () -> Unit) {
        queue.trySend(task)
    }
}
