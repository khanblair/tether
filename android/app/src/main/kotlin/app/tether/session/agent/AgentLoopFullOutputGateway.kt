package app.tether.session.agent

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.SessionStatusView
import app.tether.session.FullToolOutput
import app.tether.session.SessionGateway
import app.tether.session.SessionInfo
import app.tether.session.ThinkingEffort

/** Adapts the open session's agent gateway to the existing full-output loader. */
internal class AgentLoopFullOutputGateway(
    private val gateway: AgentLoopGateway,
) : SessionGateway {
    override fun listSessions(projectId: String): List<SessionInfo> = unsupported()

    override fun listArchived(projectId: String): List<SessionInfo> = unsupported()

    override fun archive(
        sessionId: String,
        archived: Boolean,
    ) = unsupported<Unit>()

    override fun pin(
        sessionId: String,
        pinned: Boolean,
    ) = unsupported<Unit>()

    override fun listChatSessions(): List<SessionInfo> = unsupported()

    override fun listArchivedChats(): List<SessionInfo> = unsupported()

    override fun defaultModel(provider: ProviderView): String? = unsupported()

    override fun createChatSession(
        provider: ProviderView,
        modelId: String,
    ): String = unsupported()

    override fun moveToProject(
        sessionId: String,
        projectId: String,
    ) = unsupported<Unit>()

    override fun createSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String = unsupported()

    override fun createScheduledSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String = unsupported()

    override fun createScheduledChatSession(
        provider: ProviderView,
        modelId: String,
    ): String = unsupported()

    override fun hideScheduledSessions(sessionIds: List<String>) = unsupported<Unit>()

    override fun sessionStatus(sessionId: String): SessionStatusView? = unsupported()

    override fun discardEmptySessions(minAgeMs: Long): Int = unsupported()

    override fun setMode(
        sessionId: String,
        mode: PermissionModeView,
    ) = unsupported<Unit>()

    override fun setEffort(
        sessionId: String,
        effort: ThinkingEffort?,
    ) = unsupported<Unit>()

    override fun rename(
        sessionId: String,
        title: String,
    ) = unsupported<Unit>()

    override fun toolResultFull(
        sessionId: String,
        blobId: String,
    ): FullToolOutput = gateway.toolResultFull(sessionId, blobId)

    private fun <T> unsupported(): T =
        error("The full-output loader cannot use this session gateway operation")
}
