package app.tether.session

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.SessionStatusView

/** A session gateway for unit tests. It keeps sessions in memory and records each creation. */
class FakeSessionGateway : SessionGateway {
    val sessionsByProject = mutableMapOf<String, List<SessionInfo>>()
    val models = mutableMapOf<ProviderView, String?>()
    val created = mutableListOf<Triple<String, ProviderView, String>>()
    val modes = mutableListOf<Pair<String, PermissionModeView>>()
    val renamed = mutableListOf<Pair<String, String>>()

    /** Throws this from [rename]. Set it to test a failed rename. */
    var renameError: Exception? = null

    /** Throws this from [setMode], and from nothing else. Set it to test a failed mode call. */
    var setModeError: Exception? = null

    /** Throws this from [setEffort], and from nothing else. Set it to test a failed effort call. */
    var setEffortError: Exception? = null

    /** The id [createSession] returns. */
    var nextSessionId = "new-session"

    /** Throws this from the next call of any kind, then clears itself. */
    var failNext: Exception? = null

    private fun maybeFail() {
        failNext?.let {
            failNext = null
            throw it
        }
    }

    override fun listSessions(projectId: String): List<SessionInfo> {
        maybeFail()
        return sessionsByProject[projectId].orEmpty()
    }

    /** The archived sessions the fake lists, by project. */
    val archivedByProject = mutableMapOf<String, List<SessionInfo>>()

    /** The archive calls, in order: the session id and whether it was archived. */
    val archiveCalls = mutableListOf<Pair<String, Boolean>>()

    override fun listArchived(projectId: String): List<SessionInfo> {
        maybeFail()
        return archivedByProject[projectId].orEmpty()
    }

    override fun archive(
        sessionId: String,
        archived: Boolean,
    ) {
        maybeFail()
        archiveCalls += sessionId to archived
    }

    /** The pin calls, in order: the session id and whether it was pinned. */
    val pinCalls = mutableListOf<Pair<String, Boolean>>()

    override fun pin(
        sessionId: String,
        pinned: Boolean,
    ) {
        maybeFail()
        pinCalls += sessionId to pinned
    }

    /** The chats the fake lists. */
    var chats: List<SessionInfo> = emptyList()

    /** The archived chats the fake lists. */
    var archivedChats: List<SessionInfo> = emptyList()

    override fun listChatSessions(): List<SessionInfo> {
        maybeFail()
        return chats
    }

    override fun listArchivedChats(): List<SessionInfo> {
        maybeFail()
        return archivedChats
    }

    /** The chat creations, in order: the provider and the model. */
    val createdChats = mutableListOf<Pair<ProviderView, String>>()

    override fun createChatSession(
        provider: ProviderView,
        modelId: String,
    ): String {
        maybeFail()
        createdChats += provider to modelId
        return nextSessionId
    }

    /** The moves, in order: the chat id and the project id. */
    val moves = mutableListOf<Pair<String, String>>()

    /** Throws this from [moveToProject]. Set it to test a refused move. */
    var moveError: Exception? = null

    override fun moveToProject(
        sessionId: String,
        projectId: String,
    ) {
        moveError?.let { throw it }
        moves += sessionId to projectId
    }

    override fun defaultModel(provider: ProviderView): String? {
        maybeFail()
        return models[provider]
    }

    override fun createSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String {
        maybeFail()
        created += Triple(projectId, provider, modelId)
        return nextSessionId
    }

    /**
     * The scheduled sessions made, in order, as project id, provider, and model id. A scheduled
     * chat has no project, so its project id is blank.
     */
    val scheduledCreated = mutableListOf<Triple<String, ProviderView, String>>()

    override fun createScheduledSession(
        projectId: String,
        provider: ProviderView,
        modelId: String,
    ): String {
        maybeFail()
        scheduledCreated += Triple(projectId, provider, modelId)
        return nextSessionId
    }

    override fun createScheduledChatSession(
        provider: ProviderView,
        modelId: String,
    ): String = createScheduledSession("", provider, modelId)

    /** Every batch [hideScheduledSessions] was called with. */
    val hiddenScheduled = mutableListOf<List<String>>()

    override fun hideScheduledSessions(sessionIds: List<String>) {
        maybeFail()
        hiddenScheduled += sessionIds
    }

    /** The statuses [sessionStatus] reports, by session id. */
    val statuses = mutableMapOf<String, SessionStatusView>()

    override fun sessionStatus(sessionId: String): SessionStatusView? {
        maybeFail()
        return statuses[sessionId]
    }

    /** The minimum ages [discardEmptySessions] was called with. */
    val discards = mutableListOf<Long>()

    override fun discardEmptySessions(minAgeMs: Long): Int {
        discards += minAgeMs
        return 0
    }

    override fun setMode(
        sessionId: String,
        mode: PermissionModeView,
    ) {
        setModeError?.let { throw it }
        modes += sessionId to mode
    }

    override fun rename(
        sessionId: String,
        title: String,
    ) {
        renameError?.let { throw it }
        renamed += sessionId to title
    }

    var fullOutput: FullToolOutput = FullToolOutput(text = "", truncated = false)
    var fullOutputError: Throwable? = null
    val fullOutputRequests = mutableListOf<Pair<String, String>>()

    override fun toolResultFull(
        sessionId: String,
        blobId: String,
    ): FullToolOutput {
        fullOutputRequests += sessionId to blobId
        fullOutputError?.let { throw it }
        return fullOutput
    }

    /** The effort calls, in order: the session id and the level (null clears it). */
    val efforts = mutableListOf<Pair<String, ThinkingEffort?>>()

    override fun setEffort(
        sessionId: String,
        effort: ThinkingEffort?,
    ) {
        setEffortError?.let { throw it }
        efforts += sessionId to effort
    }
}

/** A session in the given status, for tests of the lists and the status mapping. */
fun sessionInfo(
    id: String,
    status: SessionStatusView = SessionStatusView.IDLE,
    title: String = "Session $id",
    updatedAtMs: Long = 0L,
    pinned: Boolean = false,
    isChat: Boolean = false,
) = SessionInfo(
    id = id,
    title = title,
    status = status,
    updatedAtMs = updatedAtMs,
    pinned = pinned,
    isChat = isChat,
)
