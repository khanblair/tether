package app.tether.session

import app.tether.connectorplatform.ConnectorRelay
import app.tether.connectorplatform.SessionBrief
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.EventSink
import app.tether.core.generated.ImageInput
import app.tether.core.generated.MessageView
import app.tether.core.generated.ProcessView
import app.tether.core.generated.RoleView
import app.tether.core.generated.SecretVault
import app.tether.core.generated.SessionRecordView
import app.tether.core.generated.SessionRunner
import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SessionRuntimeException
import app.tether.core.generated.SessionStatusView
import app.tether.platform.AgentSessionControl
import app.tether.platform.AgentSessionRegistry
import app.tether.platform.TetherPlatform
import app.tether.session.agent.AgentLoopGateway
import app.tether.session.agent.CoreAgentLoopGateway
import app.tether.session.compose.CommandsGateway
import app.tether.session.compose.CoreCommandsGateway
import app.tether.session.compose.SkippedMention
import app.tether.session.servers.ServerProcessRegistry
import app.tether.session.servers.SessionProcessControl
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow

/**
 * Keeps the actor alive for the screen, so queued sends and interrupts reach the same turn. With
 * no [workspacesRoot] the session opens for plain chat: no workspace and no tools. With one, it
 * opens with its workspace and tools, and approvals reach the app.
 */
class SessionConnection(
    private val databasePath: String,
    vault: SecretVault,
    val sessionId: String,
    private val workspacesRoot: String? = null,
    private val requireWorkspace: Boolean = false,
    private val platform: TetherPlatform? = null,
) : AutoCloseable,
    SessionProcessControl,
    AgentSessionControl {
    private val events = MutableSharedFlow<CoreEventView>(extraBufferCapacity = 64)
    val changes: SharedFlow<CoreEventView> = events
    private val sink =
        object : EventSink {
            override fun onEvent(event: CoreEventView) {
                ServerProcessRegistry.onEvent(event)
                ConnectorRelay.onEvent(event) { SessionBrief(record.title, lastReply()) }
                events.tryEmit(event)
            }
        }
    private val runtime = SessionRuntime(databasePath, vault, sink)

    @Volatile
    private var runner: SessionRunner =
        try {
            openRunner()
        } catch (error: SessionRuntimeException) {
            runtime.close()
            throw error
        }

    private val record: SessionRecordView =
        try {
            runtime.loadSession(sessionId)
        } catch (error: SessionRuntimeException) {
            runner.close()
            runtime.close()
            throw error
        }

    /** The project this session belongs to. A chat's id is its hidden workspace, not a project. */
    val projectId: String = record.projectId

    /** True when this session is a chat, which has no project and no shell. */
    val isChat: Boolean = record.isChat

    init {
        platform?.bind(runtime)
        AgentSessionRegistry.register(sessionId, record.title, record.projectId, this)
        ServerProcessRegistry.register(sessionId, runner.listProcesses())
        ServerProcessRegistry.attach(sessionId, this)
    }

    init {
        rearmBypass()
    }

    /**
     * Model, mode, rename, and usage calls. They use this runtime, not a second one, because the
     * core drops a session's runner from the runtime that changed it.
     */
    val settings: SessionSettingsGateway = CoreSessionSettingsGateway(lazyOf(runtime))

    /** The model of this session, found once per provider and id for the snapshot. */
    internal val modelLookup = ModelLookup()

    /** The composer's slash commands: the command sheet and command resolution. */
    val commands: CommandsGateway = CoreCommandsGateway(lazyOf(runtime), isChat = isChat)

    /** The agent-loop calls: approvals, questions, checklist, plan, budget, and interruptions. */
    val agent: AgentLoopGateway = CoreAgentLoopGateway(lazyOf(runtime))

    /** Rewinds run on this connection's runner, so their events reach [changes]. */
    val rewinder: SessionRewinder = CoreSessionRewinder { runner }

    fun transcript(): List<MessageView> = runtime.transcript(sessionId)

    /** The text of the newest assistant message, or empty when there is none yet. */
    override fun lastReply(): String =
        runtime
            .transcript(sessionId)
            .lastOrNull { it.role == RoleView.ASSISTANT && plainText(it).isNotBlank() }
            ?.let(::plainText)
            .orEmpty()

    /** Current persisted status after a background send returns. */
    fun status(): SessionStatusView = runtime.loadSession(sessionId).status

    /** Reads the session's background processes without waiting for a running turn. */
    override fun listProcesses(): List<ProcessView> = runner.listProcesses()

    /** Stops a session-owned background process without waiting for a running turn. */
    override fun stopProcess(processId: String) = runner.stopProcess(processId)

    /** Sends a turn and returns the `@` mentions the core could not attach, with the reasons. */
    fun send(text: String): List<SkippedMention> {
        AgentSessionRegistry.markRunning(sessionId)
        val outcome = runner.sendMessageWithOutcome(text)
        return outcome.skippedPaths.zip(outcome.skippedReasons, ::SkippedMention)
    }

    /** Sends text and image inputs as one turn. The caller reads images off the main thread. */
    fun send(
        text: String,
        images: List<ImageInput>,
    ) {
        AgentSessionRegistry.markRunning(sessionId)
        runner.sendMessageWithImages(text, images)
    }

    /** Hides earlier messages from future context. The transcript keeps them. */
    fun clearContext() {
        runner.clearContext()
    }

    /** Compacts this session and keeps the optional focus in the generated summary. */
    fun compact(focus: String?) {
        runtime.compact(sessionId, focus?.ifBlank { null })
    }

    /** Runs a user command through the core's default executor and returns its output. */
    fun runUserCommand(command: String): String = runtime.runUserCommand(sessionId, command, null)

    /** The whole session as Markdown, for saving to a file. */
    fun exportMarkdown(): String = runtime.exportSession(sessionId)

    override fun stop() {
        runner.interrupt()
    }

    override fun approve(toolCallId: String) {
        runtime.approve(sessionId, toolCallId, false)
    }

    override fun deny(toolCallId: String) {
        runtime.deny(sessionId, toolCallId, null)
    }

    override fun setAppForeground(foreground: Boolean) {
        runtime.setAppForeground(foreground)
    }

    /**
     * Replaces the runner after a model or mode change. The core drops the old runner then, so
     * the next turn uses the new model or mode. Call it off the main thread, with no turn running.
     */
    fun reopen() {
        val old = runner
        runner = coreCall { openRunner() }
        old.close()
        rearmBypass()
        ServerProcessRegistry.register(sessionId, runner.listProcesses())
    }

    /**
     * Turns Bypass back on in a new runner when the person unlocked it in this app run and the
     * session still remembers it. A new runner starts with Bypass off, and a model or screen
     * change should not end it. After an app restart nothing is unlocked, so the screen asks.
     */
    private fun rearmBypass() {
        if (!BypassGrants.isGranted(sessionId)) return
        try {
            if (runtime.bypassSaved(sessionId)) runtime.enableBypass(sessionId)
        } catch (_: SessionRuntimeException) {
            // The session opens in its saved mode, and the mode sheet offers Bypass again.
        }
    }

    override fun close() {
        AgentSessionRegistry.unregister(sessionId, this)
        platform?.unbind(runtime)
        ServerProcessRegistry.close(sessionId)
        runner.close()
        runtime.close()
    }

    /**
     * Opens the runner. With a workspace root, it also turns interactive approvals on. When the
     * workspace is unavailable, such as a missing project folder, it opens plain chat instead.
     */
    private fun openRunner(): SessionRunner {
        val root = workspacesRoot ?: return runtime.openSession(sessionId)
        val workspace = { openWorkspaceRunner(root) }
        return if (requireWorkspace) {
            workspace()
        } else {
            openWithFallback(workspace = workspace, plain = { runtime.openSession(sessionId) })
        }
    }

    private fun openWorkspaceRunner(root: String): SessionRunner =
        runtime.openSessionWithWorkspace(sessionId, root).also {
            runtime.setInteractiveApprovals(true)
        }
}

/**
 * Runs [workspace]. Only [SessionRuntimeException.Unavailable] falls back to [plain]; every other
 * error reaches the caller unchanged.
 */
internal fun <T> openWithFallback(
    workspace: () -> T,
    plain: () -> T,
): T =
    try {
        workspace()
    } catch (_: SessionRuntimeException.Unavailable) {
        plain()
    }
