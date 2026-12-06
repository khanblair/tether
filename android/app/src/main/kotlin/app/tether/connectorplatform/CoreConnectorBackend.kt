package app.tether.connectorplatform

import app.tether.core.generated.ConnectorActionView
import app.tether.core.generated.ConnectorRuntime
import app.tether.core.generated.ConnectorRuntimeException
import app.tether.settings.connectors.ConnectorFailure

/**
 * The connector service's view of the core [ConnectorRuntime]. The runtime opens on first use,
 * which runs off the main thread.
 */
internal class CoreConnectorBackend(
    lazyRuntime: Lazy<ConnectorRuntime>,
) : ConnectorBackend {
    private val runtime: ConnectorRuntime by lazyRuntime

    override fun startPolling() = runtime.startPolling()

    override fun pollOnce(waitMs: Long): ConnectorPoll =
        try {
            val result = runtime.pollOnce(waitMs)
            ConnectorPoll.Batch(result.actions.map(ConnectorActionView::toAction), result.retryInMs)
        } catch (_: ConnectorRuntimeException.InvalidCredentials) {
            ConnectorPoll.Stopped(ConnectorFailure.BadToken)
        } catch (_: ConnectorRuntimeException.Conflict) {
            ConnectorPoll.Stopped(ConnectorFailure.Conflict)
        } catch (_: ConnectorRuntimeException.NotConfigured) {
            ConnectorPoll.Stopped(ConnectorFailure.Unknown)
        } catch (_: ConnectorRuntimeException.Cancelled) {
            ConnectorPoll.Batch(emptyList(), CANCELLED_PAUSE_MS)
        } catch (_: ConnectorRuntimeException) {
            ConnectorPoll.Batch(emptyList(), FAILED_PAUSE_MS)
        }

    override fun cancelPoll() = runtime.cancelPoll()

    override fun sendText(
        chatId: String,
        text: String,
    ) = runtime.sendText(chatId, text)

    override fun resolveApproval(token: String): ApprovalTarget? =
        runtime.resolveApproval(token)?.let { ApprovalTarget(it.sessionId, it.toolCallId) }

    override fun announceApproval(
        sessionTitle: String,
        tool: String,
        target: String,
        sessionId: String,
        toolCallId: String,
    ) {
        runtime.announceApproval(sessionTitle, tool, target, sessionId, toolCallId)
    }

    override fun announceResult(
        sessionTitle: String,
        status: String,
        lastReply: String,
    ) = runtime.announceResult(sessionTitle, status, lastReply)

    override fun answeredInApp(
        sessionId: String,
        toolCallId: String,
        approved: Boolean,
    ) = runtime.answeredInApp(sessionId, toolCallId, approved)

    override fun expireSessionApprovals(sessionId: String) =
        runtime.expireSessionApprovals(sessionId)

    override fun pendingApprovalCount(): Int = runtime.pendingApprovals().size

    private companion object {
        /** A poll the core cancelled for another reason: wait a moment so the loop never spins. */
        const val CANCELLED_PAUSE_MS = 1_000L

        /** An unexpected failure: the core's own back-off covers network errors. */
        const val FAILED_PAUSE_MS = 5_000L
    }
}

/** The core's action as the app's. */
internal fun ConnectorActionView.toAction(): ConnectorAction =
    when (this) {
        is ConnectorActionView.StartTask -> ConnectorAction.StartTask(chatId, project, task)
        is ConnectorActionView.Approve -> ConnectorAction.Approve(token)
        is ConnectorActionView.Deny -> ConnectorAction.Deny(token)
        is ConnectorActionView.Stop -> ConnectorAction.Stop(chatId)
        is ConnectorActionView.ListProjects -> ConnectorAction.ListProjects(chatId)
        is ConnectorActionView.Status -> ConnectorAction.Status(chatId)
        is ConnectorActionView.Paired -> ConnectorAction.Paired(chatId)
    }
