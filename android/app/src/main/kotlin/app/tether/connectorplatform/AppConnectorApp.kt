package app.tether.connectorplatform

import android.content.Context
import app.tether.R
import app.tether.core.generated.PermissionModeView
import app.tether.di.AppModule
import app.tether.platform.AgentSessionRegistry
import app.tether.session.SessionConnection
import app.tether.session.StartResult
import kotlinx.coroutines.CancellationException
import java.util.concurrent.ConcurrentHashMap

/**
 * What a chat can do in the app, over the real session code. A session a chat starts runs in Ask
 * mode, whatever the project default is, and its first message is marked as coming from the chat.
 */
internal class AppConnectorApp(
    private val context: Context,
    private val module: AppModule,
    private val pendingApprovals: () -> Int,
) : ConnectorApp {
    private val connections = ConcurrentHashMap<String, SessionConnection>()

    override fun projects(): List<ConnectorProject> =
        module.home.projects
            .projects()
            .sortedByDescending { it.lastActivityAt }
            .map { ConnectorProject(it.id, it.name) }

    @Suppress("TooGenericExceptionCaught")
    override suspend fun start(
        project: ConnectorProject,
        firstMessage: String,
    ): StartOutcome =
        try {
            when (val result = module.sessionStarter.start(project.id)) {
                is StartResult.Started -> begin(result.sessionId, firstMessage)
                StartResult.NoKey -> StartOutcome.NoKey
                StartResult.NoModels -> StartOutcome.NoModels
                StartResult.Failed -> StartOutcome.Failed
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            StartOutcome.Failed
        }

    /** Forces Ask mode, opens the session so approvals reach it, and sends the first message. */
    @Suppress("TooGenericExceptionCaught")
    private fun begin(
        sessionId: String,
        firstMessage: String,
    ): StartOutcome {
        module.sessionGateway.setMode(sessionId, PermissionModeView.ASK)
        val connection =
            SessionConnection(
                databasePath = module.databasePath,
                vault = module.vault,
                sessionId = sessionId,
                workspacesRoot = module.workspacesRoot,
                requireWorkspace = true,
                platform = module.platform,
            )
        connections[sessionId] = connection
        try {
            connection.send("${context.getString(R.string.connector_via_telegram)} $firstMessage")
        } catch (error: Exception) {
            release(sessionId)
            throw error
        }
        return StartOutcome.Started(sessionId)
    }

    override fun approve(target: ApprovalTarget): Boolean =
        AgentSessionRegistry.approve(target.sessionId, target.toolCallId)

    override fun deny(target: ApprovalTarget): Boolean =
        AgentSessionRegistry.deny(target.sessionId, target.toolCallId)

    override fun stop(sessionId: String): Boolean = AgentSessionRegistry.stop(sessionId)

    override fun snapshot(): AppSnapshot =
        AppSnapshot(AgentSessionRegistry.titles(), pendingApprovals())

    /** Closes the connection of a session a chat started, once its turn is over. */
    fun release(sessionId: String) {
        connections.remove(sessionId)?.close()
    }

    /** Closes every connection a chat started. Called when the service stops. */
    fun releaseAll() {
        connections.keys.toList().forEach(::release)
    }
}
