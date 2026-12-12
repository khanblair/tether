package app.tether.session

import app.tether.core.generated.CoreEventView
import app.tether.core.generated.EventSink
import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.SecretVault
import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SessionRuntimeException
import app.tether.core.generated.SessionStatusView

/** One saved session as the project and home screens use it. */
data class SessionInfo(
    val id: String,
    val title: String,
    val status: SessionStatusView,
    val updatedAtMs: Long,
    val pinned: Boolean = false,
    /** True for a chat, which belongs to no visible project. */
    val isChat: Boolean = false,
)

/** The full text of one offloaded tool result. [truncated] is true when it passed the 4 MiB cap. */
data class FullToolOutput(
    val text: String,
    val truncated: Boolean,
)

/**
 * What the session-list screens need from the Rust core. Every call blocks, so callers run it off
 * the main thread. A fake implements this in unit tests.
 */
interface SessionGateway {
    /** The sessions of [projectId], newest first, as the core orders them. */
    fun listSessions(projectId: String): List<SessionInfo>

    /** The archived sessions of [projectId], newest first. */
    fun listArchived(projectId: String): List<SessionInfo>

    /** Hides [sessionId] from the lists (true) or shows it again (false). */
    fun archive(
        sessionId: String,
        archived: Boolean,
    )

    /** Pins [sessionId] (true) or unpins it (false). A pin is not activity; it works mid-turn. */
    fun pin(
        sessionId: String,
        pinned: Boolean,
    )

    /** The chat sessions, newest first. A chat belongs to no visible project. */
    fun listChatSessions(): List<SessionInfo>

    /** The archived chat sessions, newest first. */
    fun listArchivedChats(): List<SessionInfo>

    /** The first model in [provider]'s saved list, or null when the list is empty. */
    fun defaultModel(provider: ProviderView): String?

    /**
     * Starts a chat, a session with no project and no way to run commands, and returns its id. An
     * unused empty chat is reused, so starting twice never leaves two empty chats.
     */
    fun createChatSession(
        provider: ProviderView,
        modelId: String,
    ): String

    /**
     * Moves the chat [sessionId] into the project [projectId]. The chat's files are copied into the
     * project, and the session becomes a project session. A refusal arrives as a
     * [SessionSettingsException].
     */
    fun moveToProject(
        sessionId: String,
        projectId: String,
    )

    /**
     * Starts a session in the project [projectId] and returns its id. An unused empty session of
     * the project is reused, so starting twice never leaves two empty sessions.
     */
    fun createSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String

    /**
     * Starts a session for a scheduled run in the project [projectId] and returns its id. It is
     * always new, never an unused empty session, and every list leaves it out. The schedule's run
     * history opens it by id.
     */
    fun createScheduledSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String

    /**
     * Starts a session for a scheduled run that has no project: a chat, with no project files or
     * shell. It is always new, and every list leaves it out, like [createScheduledSession].
     */
    fun createScheduledChatSession(
        provider: ProviderView,
        modelId: String,
    ): String

    /** Leaves the sessions of earlier scheduled runs out of every list. Safe to repeat. */
    fun hideScheduledSessions(sessionIds: List<String>)

    /** The status of [sessionId], found even when no list shows it, or null when it is gone. */
    fun sessionStatus(sessionId: String): SessionStatusView?

    /**
     * Deletes the sessions with no message that were last changed more than [minAgeMs] ago and are
     * not open. Returns how many it deleted.
     */
    fun discardEmptySessions(minAgeMs: Long): Int

    /** Sets the permission mode of [sessionId]. Used right after creation, before any turn. */
    fun setMode(
        sessionId: String,
        mode: PermissionModeView,
    )

    /** Sets the thinking effort of [sessionId], or clears it with null. Used after creation. */
    fun setEffort(
        sessionId: String,
        effort: ThinkingEffort?,
    )

    /** Renames [sessionId] to [title]. The caller trims the title and never sends a blank one. */
    fun rename(
        sessionId: String,
        title: String,
    )

    /** The full output stored under [blobId] for a tool result of [sessionId], capped at 4 MiB. */
    fun toolResultFull(
        sessionId: String,
        blobId: String,
    ): FullToolOutput
}

/**
 * The real gateway over the UniFFI [SessionRuntime]. The runtime opens on the first call, which
 * runs off the main thread. Lists and creation need no events, so the sink drops them.
 */
class CoreSessionGateway(
    private val databasePath: String,
    private val vault: SecretVault,
) : SessionGateway {
    private val runtime: SessionRuntime by lazy {
        SessionRuntime(databasePath, vault, DroppedEvents)
    }

    override fun listSessions(projectId: String): List<SessionInfo> =
        runtime.listSessions(projectId).map { record ->
            SessionInfo(
                id = record.id,
                title = record.title,
                status = record.status,
                updatedAtMs = record.updatedAtMs,
                pinned = record.pinned,
            )
        }

    override fun listArchived(projectId: String): List<SessionInfo> =
        runtime.listArchivedSessions(projectId).map { record ->
            SessionInfo(
                id = record.id,
                title = record.title,
                status = record.status,
                updatedAtMs = record.updatedAtMs,
                pinned = record.pinned,
            )
        }

    override fun archive(
        sessionId: String,
        archived: Boolean,
    ) = coreCall { runtime.archiveSession(sessionId, archived) }

    override fun pin(
        sessionId: String,
        pinned: Boolean,
    ) = coreCall { runtime.pinSession(sessionId, pinned) }

    override fun listChatSessions(): List<SessionInfo> =
        runtime.listChatSessions().map { record ->
            SessionInfo(
                id = record.id,
                title = record.title,
                status = record.status,
                updatedAtMs = record.updatedAtMs,
                pinned = record.pinned,
                isChat = true,
            )
        }

    override fun listArchivedChats(): List<SessionInfo> =
        runtime.listArchivedChatSessions().map { record ->
            SessionInfo(
                id = record.id,
                title = record.title,
                status = record.status,
                updatedAtMs = record.updatedAtMs,
                pinned = record.pinned,
                isChat = true,
            )
        }

    override fun defaultModel(provider: ProviderView): String? = runtime.defaultModel(provider)

    override fun createChatSession(
        provider: ProviderView,
        modelId: String,
    ): String = runtime.startChatSession(provider, modelId).id

    override fun moveToProject(
        sessionId: String,
        projectId: String,
    ) {
        coreCall { runtime.moveSessionToProject(sessionId, projectId) }
    }

    override fun createSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String = runtime.startSession(projectId, provider, modelId).id

    override fun createScheduledSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String = runtime.createScheduledSession(projectId, provider, modelId).id

    override fun createScheduledChatSession(
        provider: ProviderView,
        modelId: String,
    ): String = runtime.createScheduledChatSession(provider, modelId).id

    override fun hideScheduledSessions(sessionIds: List<String>) {
        if (sessionIds.isNotEmpty()) coreCall { runtime.markSessionsScheduled(sessionIds) }
    }

    override fun sessionStatus(sessionId: String): SessionStatusView? =
        try {
            runtime.loadSession(sessionId).status
        } catch (_: SessionRuntimeException.NotFound) {
            null
        }

    override fun discardEmptySessions(minAgeMs: Long): Int =
        coreCall { runtime.discardEmptySessions(minAgeMs) }.toInt()

    override fun setMode(
        sessionId: String,
        mode: PermissionModeView,
    ) = runtime.setSessionMode(sessionId, mode)

    override fun setEffort(
        sessionId: String,
        effort: ThinkingEffort?,
    ) = coreCall { runtime.setSessionReasoning(sessionId, effort?.toCore()) }

    override fun rename(
        sessionId: String,
        title: String,
    ) = coreCall { runtime.renameSession(sessionId, title) }

    override fun toolResultFull(
        sessionId: String,
        blobId: String,
    ): FullToolOutput =
        runtime.toolResultFull(sessionId, blobId).let { view ->
            FullToolOutput(text = view.text, truncated = view.truncated)
        }
}

/** The event sink for list and create calls. No turn runs through it, so events are dropped. */
private object DroppedEvents : EventSink {
    override fun onEvent(event: CoreEventView) = Unit
}
