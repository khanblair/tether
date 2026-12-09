package app.tether.home

import android.content.Context
import androidx.core.content.edit
import app.tether.design.components.SessionState

/**
 * The failed sessions the person dismissed from Needs you. A dismissal covers one failure: it is
 * kept with the session's last update time, so the session shows again when it fails again.
 */
interface FailureDismissals {
    fun isDismissed(
        sessionId: String,
        updatedAt: Long,
    ): Boolean

    fun dismiss(
        sessionId: String,
        updatedAt: Long,
    )
}

/** Keeps the dismissals in preferences, so they last across app restarts. */
class PrefsFailureDismissals(
    context: Context,
) : FailureDismissals {
    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    override fun isDismissed(
        sessionId: String,
        updatedAt: Long,
    ): Boolean = key(sessionId, updatedAt) in keys()

    override fun dismiss(
        sessionId: String,
        updatedAt: Long,
    ) {
        prefs.edit { putStringSet(KEYS, keys() + key(sessionId, updatedAt)) }
    }

    // A copy, because the set a preference hands back must not be changed.
    private fun keys(): Set<String> = prefs.getStringSet(KEYS, null)?.toSet().orEmpty()

    private companion object {
        const val FILE = "failure_dismissals"
        const val KEYS = "keys"
    }
}

private fun key(
    sessionId: String,
    updatedAt: Long,
) = "$sessionId:$updatedAt"

/**
 * The sessions with each dismissed failure shown as Idle, so Home, the menu dot, and the Sessions
 * screen all stop calling it out. A session that fails again has a new update time and returns.
 */
class DismissingSessionsSource(
    private val inner: SessionsSource,
    private val dismissals: FailureDismissals,
) : SessionsSource {
    override fun sessions(): List<SessionSummary> =
        inner.sessions().map { session ->
            if (session.state == SessionState.Failed &&
                dismissals.isDismissed(session.id, session.updatedAt)
            ) {
                session.copy(state = SessionState.Idle)
            } else {
                session
            }
        }

    override fun archivedSessions(): List<SessionSummary> = inner.archivedSessions()
}
