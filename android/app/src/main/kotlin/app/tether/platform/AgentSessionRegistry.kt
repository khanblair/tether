package app.tether.platform

import java.util.concurrent.ConcurrentHashMap

/** The calls a notification action may make on an open interactive session. */
interface AgentSessionControl {
    /** Stops the current turn. */
    fun stop()

    /** Answers an approval. */
    fun approve(toolCallId: String)

    /** Denies an approval. */
    fun deny(toolCallId: String)

    /** Tells the core whether the app is visible. */
    fun setAppForeground(foreground: Boolean)

    /** The text of the newest assistant reply, or empty when there is none yet. Blocks briefly. */
    fun lastReply(): String
}

/** Text used by the run notification. */
data class AgentSessionNotice(
    val sessionId: String,
    val title: String,
    val project: String,
    val progress: String? = null,
)

/** What a finished-turn notification shows about an open session: its title and newest reply. */
data class SessionGlimpse(
    val title: String,
    val lastReply: String,
)

/** Keeps the live session controls available to services and broadcast receivers. */
object AgentSessionRegistry {
    private val sessions = ConcurrentHashMap<String, RegisteredSession>()
    private var activeSessionId: String? = null
    private var foreground = false

    @Synchronized
    fun register(
        sessionId: String,
        title: String,
        project: String,
        control: AgentSessionControl,
    ) {
        sessions[sessionId] = RegisteredSession(sessionId, title, project, control)
        control.setAppForeground(foreground)
    }

    @Synchronized
    fun unregister(sessionId: String) {
        sessions.remove(sessionId)
        if (activeSessionId == sessionId) activeSessionId = null
    }

    /**
     * Removes the entry only while [control] still owns it. A second connection to the same
     * session replaces the first, so the first one closing must not remove the second.
     */
    @Synchronized
    fun unregister(
        sessionId: String,
        control: AgentSessionControl,
    ) {
        if (sessions[sessionId]?.control === control) unregister(sessionId)
    }

    /** The titles of the open sessions. */
    @Synchronized
    fun titles(): List<String> = sessions.values.map { it.title }

    @Synchronized
    fun setAppForeground(value: Boolean) {
        foreground = value
        sessions.values.forEach { it.control.setAppForeground(value) }
    }

    @Synchronized
    fun markRunning(sessionId: String) {
        if (sessions.containsKey(sessionId)) activeSessionId = sessionId
    }

    @Synchronized
    fun isAppForeground(): Boolean = foreground

    @Synchronized
    fun updateProgress(
        sessionId: String,
        progress: String,
    ) {
        sessions[sessionId]?.progress = progress
        activeSessionId = sessionId
    }

    fun stop(sessionId: String): Boolean =
        sessions[sessionId]?.control?.let { control ->
            control.stop()
            true
        } ?: false

    fun approve(
        sessionId: String,
        toolCallId: String,
    ): Boolean =
        sessions[sessionId]?.control?.let { control ->
            control.approve(toolCallId)
            true
        } ?: false

    fun deny(
        sessionId: String,
        toolCallId: String,
    ): Boolean =
        sessions[sessionId]?.control?.let { control ->
            control.deny(toolCallId)
            true
        } ?: false

    /**
     * The title and the newest reply of an open session, or null when it is not open. The reply is
     * read from the core, so call this off the main thread and off the core's event thread.
     */
    fun glimpse(sessionId: String): SessionGlimpse? {
        val session = synchronized(this) { sessions[sessionId] } ?: return null
        return SessionGlimpse(session.title, session.control.lastReply())
    }

    @Synchronized
    fun notice(sessionId: String? = null): AgentSessionNotice? {
        val selected = sessionId ?: activeSessionId
        val value = selected?.let(sessions::get) ?: sessions.values.firstOrNull() ?: return null
        return AgentSessionNotice(value.sessionId, value.title, value.project, value.progress)
    }

    @Synchronized
    fun clearForTests() {
        sessions.clear()
        activeSessionId = null
        foreground = false
    }

    private class RegisteredSession(
        val sessionId: String,
        val title: String,
        val project: String,
        val control: AgentSessionControl,
        @Volatile var progress: String? = null,
    )
}
