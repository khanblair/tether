package app.tether.session

import java.util.concurrent.ConcurrentHashMap

/**
 * The sessions whose Bypass the person turned on with the screen lock since the app started. The
 * core remembers that a session was in Bypass, but only this set says the lock was checked in this
 * app run. A session in the set gets Bypass back without a new check when its runner reopens, such
 * as after a model change or when its screen is opened again. After a restart the set is empty, so
 * the screen asks for the lock once before Bypass comes back.
 */
object BypassGrants {
    private val granted: MutableSet<String> = ConcurrentHashMap.newKeySet()

    /** The person unlocked Bypass for [sessionId] in this app run. */
    fun grant(sessionId: String) {
        granted += sessionId
    }

    /** Bypass ended for [sessionId], so a later reopen must not bring it back. */
    fun revoke(sessionId: String) {
        granted -= sessionId
    }

    /** Whether Bypass was unlocked for [sessionId] in this app run. */
    fun isGranted(sessionId: String): Boolean = sessionId in granted

    /** Empties the set. For tests. */
    internal fun clearForTests() {
        granted.clear()
    }
}
