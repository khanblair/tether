package app.tether.session

import app.tether.core.generated.SessionRuntime

/**
 * The Bypass calls of a session. Bypass is on only in the open session, and it needs the screen
 * lock to turn on. The session also remembers that it was in Bypass, so the app can ask for the
 * lock again and turn it back on after a restart. Every call blocks.
 */
interface SessionBypassGateway {
    /** Whether in-memory Bypass is on for the open session. False when the session is not open. */
    fun bypassActive(sessionId: String): Boolean

    /**
     * Whether the session was in Bypass when it was last used. This is a saved reminder, not a
     * permission: Bypass is only on after [enableBypass] on the open session.
     */
    fun bypassSaved(sessionId: String): Boolean

    /**
     * Turns Bypass on for the open session and saves the reminder. Bypass itself is never saved:
     * it needs the screen lock again in a new app run.
     */
    fun enableBypass(sessionId: String)

    /** Turns Bypass off and clears the reminder, so the session returns to its saved mode. */
    fun disableBypass(sessionId: String)
}

/** The real Bypass calls over the UniFFI [SessionRuntime]. */
class CoreSessionBypassGateway(
    private val runtime: Lazy<SessionRuntime>,
) : SessionBypassGateway {
    override fun bypassActive(sessionId: String): Boolean =
        try {
            coreCall { runtime.value.bypassActive(sessionId) }
        } catch (error: SessionSettingsException) {
            if (error.failure == SessionFailure.NOT_FOUND) false else throw error
        }

    override fun bypassSaved(sessionId: String): Boolean =
        coreCall { runtime.value.bypassSaved(sessionId) }

    override fun enableBypass(sessionId: String) =
        coreCall { runtime.value.enableBypass(sessionId) }

    override fun disableBypass(sessionId: String) =
        coreCall { runtime.value.disableBypass(sessionId) }
}
