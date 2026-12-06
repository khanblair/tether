package app.tether.settings.connectors

/**
 * A scripted [GoogleGateway]. It records each call and fails a call when the matching failure is
 * set. The sign-in calls return at once, so a test sets [completeFailure] to end a sign-in.
 */
class FakeGoogleGateway(
    var current: GoogleStatus = GoogleStatus(available = true, signedIn = false, account = null),
    var code: GoogleCode = GoogleCode("ABCD-EFGH", "https://www.google.com/device", 1_800L),
    var account: String? = "blair@example.com",
) : GoogleGateway {
    var statusFailure: GoogleFailure? = null
    var startFailure: GoogleFailure? = null

    /** Runs inside [status], while the read is in flight, so a test can act in the middle. */
    var whileReading: () -> Unit = {}

    /** Runs inside [completeSignIn], while the sign-in is waiting, so a test can look at it. */
    var whileCompleting: () -> Unit = {}

    /** What [completeSignIn] throws, or null for a successful sign-in. */
    var completeFailure: Exception? = null
    var disconnectResult: Boolean = true
    var disconnectFailure: GoogleFailure? = null

    var statusCalls = 0
    var startCalls = 0
    var completeCalls = 0
    var cancelCalls = 0
    var disconnectCalls = 0

    override fun status(): GoogleStatus {
        statusCalls++
        whileReading()
        statusFailure?.let { throw GoogleCallFailed(it) }
        return current
    }

    override fun startSignIn(): GoogleCode {
        startCalls++
        startFailure?.let { throw GoogleCallFailed(it) }
        return code
    }

    override fun completeSignIn(): String? {
        completeCalls++
        whileCompleting()
        completeFailure?.let { throw it }
        current = GoogleStatus(available = true, signedIn = true, account = account)
        return account
    }

    override fun cancelSignIn() {
        cancelCalls++
    }

    override fun disconnect(): Boolean {
        disconnectCalls++
        disconnectFailure?.let { throw GoogleCallFailed(it) }
        if (disconnectResult) {
            current = GoogleStatus(available = true, signedIn = false, account = null)
        }
        return disconnectResult
    }

    companion object {
        /** A signed-in status for [account]. */
        fun signedInStatus(account: String? = "blair@example.com"): GoogleStatus =
            GoogleStatus(available = true, signedIn = true, account = account)
    }
}
