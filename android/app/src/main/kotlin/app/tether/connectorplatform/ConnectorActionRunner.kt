package app.tether.connectorplatform

import java.util.concurrent.ConcurrentHashMap

/** A project a chat can name. The chat numbers them from 1 in list order. */
internal data class ConnectorProject(
    val id: String,
    val name: String,
)

/** The session and tool call that one approval button answers. */
internal data class ApprovalTarget(
    val sessionId: String,
    val toolCallId: String,
)

/** What starting a session for a chat came to. */
internal sealed interface StartOutcome {
    data class Started(
        val sessionId: String,
    ) : StartOutcome

    data object NoKey : StartOutcome

    data object NoModels : StartOutcome

    data object Failed : StartOutcome
}

/** A short picture of the app for `/status`. */
internal data class AppSnapshot(
    val runningTitles: List<String>,
    val pendingApprovals: Int,
)

/** What a chat can ask the app to do. Implemented over the real session code. */
internal interface ConnectorApp {
    /** The projects, most recently used first. */
    fun projects(): List<ConnectorProject>

    /**
     * Starts a session in Ask mode in [project] and sends [firstMessage], marked with [via] so the
     * session shows which chat it came from.
     */
    suspend fun start(
        project: ConnectorProject,
        firstMessage: String,
        via: String,
    ): StartOutcome

    /**
     * Answers a tool call the way the lock-screen buttons do. False when no such session is
     * open.
     */
    fun approve(target: ApprovalTarget): Boolean

    fun deny(target: ApprovalTarget): Boolean

    /** Stops [sessionId]. False when it is not open. */
    fun stop(sessionId: String): Boolean

    fun snapshot(): AppSnapshot
}

/** What the runner sends back to a chat and the approval tokens it resolves. */
internal interface ConnectorOutbox {
    fun sendText(
        chatId: String,
        text: String,
    )

    /** Marks the token used and returns what it answers, or null when it is spent or unknown. */
    fun resolveApproval(token: String): ApprovalTarget?
}

/** The sentences the runner sends. They live in `strings.xml`. */
internal interface ConnectorTexts {
    /** The mark that goes before a task a chat started, such as "[via Telegram]". */
    fun via(): String

    fun paired(): String

    fun noProjects(): String

    fun projectList(names: List<String>): String

    fun noMatch(query: String): String

    fun started(projectName: String): String

    fun noKey(): String

    fun noModels(): String

    fun startFailed(): String

    fun stopped(): String

    fun nothingToStop(): String

    fun status(snapshot: AppSnapshot): String
}

/** Runs the actions a chat asked for. Every reply goes through [ConnectorOutbox]. */
internal class ConnectorActionRunner(
    private val app: ConnectorApp,
    private val outbox: ConnectorOutbox,
    private val texts: ConnectorTexts,
) {
    private val lastSessionByChat = ConcurrentHashMap<String, String>()

    /** Runs one action. */
    suspend fun run(action: ConnectorAction) {
        when (action) {
            is ConnectorAction.StartTask -> startTask(action)
            is ConnectorAction.Approve -> answer(action.token, approve = true)
            is ConnectorAction.Deny -> answer(action.token, approve = false)
            is ConnectorAction.Stop -> stop(action.chatId)
            is ConnectorAction.ListProjects -> listProjects(action.chatId)
            is ConnectorAction.Status ->
                outbox.sendText(action.chatId, texts.status(app.snapshot()))
            is ConnectorAction.Paired -> outbox.sendText(action.chatId, texts.paired())
        }
    }

    private suspend fun startTask(action: ConnectorAction.StartTask) {
        val projects = app.projects()
        if (projects.isEmpty()) {
            outbox.sendText(action.chatId, texts.noProjects())
            return
        }
        val project = matchProject(projects, action.project)
        if (project == null) {
            outbox.sendText(action.chatId, texts.noMatch(action.project))
            return
        }
        val outcome = app.start(project, action.task, texts.via())
        if (outcome is StartOutcome.Started) lastSessionByChat[action.chatId] = outcome.sessionId
        outbox.sendText(action.chatId, startReply(outcome, project))
    }

    private fun startReply(
        outcome: StartOutcome,
        project: ConnectorProject,
    ): String =
        when (outcome) {
            is StartOutcome.Started -> texts.started(project.name)
            StartOutcome.NoKey -> texts.noKey()
            StartOutcome.NoModels -> texts.noModels()
            StartOutcome.Failed -> texts.startFailed()
        }

    private fun answer(
        token: String,
        approve: Boolean,
    ) {
        val target = outbox.resolveApproval(token) ?: return
        if (approve) app.approve(target) else app.deny(target)
    }

    private fun stop(chatId: String) {
        val sessionId = lastSessionByChat.remove(chatId)
        val stopped = sessionId != null && app.stop(sessionId)
        outbox.sendText(chatId, if (stopped) texts.stopped() else texts.nothingToStop())
    }

    private fun listProjects(chatId: String) {
        val names = app.projects().map(ConnectorProject::name)
        outbox.sendText(
            chatId,
            if (names.isEmpty()) texts.noProjects() else texts.projectList(names),
        )
    }
}

/** A project by its 1-based number or by its name, ignoring case. Null when nothing matches. */
internal fun matchProject(
    projects: List<ConnectorProject>,
    query: String,
): ConnectorProject? {
    val trimmed = query.trim()
    val number = trimmed.toIntOrNull()
    return if (number != null) {
        projects.getOrNull(number - 1)
    } else {
        projects.firstOrNull { it.name.equals(trimmed, ignoreCase = true) }
    }
}
