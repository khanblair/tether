package app.tether.settings.connectors

/**
 * Whether Google sign-in is built into this build, whether an account is signed in, and which
 * account it is. [account] is null when nothing is signed in or Google gave no address.
 */
data class GoogleStatus(
    val available: Boolean,
    val signedIn: Boolean,
    val account: String?,
)

/**
 * The code the person types on the Google page. [verificationUrl] is the page to open, and
 * [expiresInSeconds] is how long the code stays valid.
 */
data class GoogleCode(
    val userCode: String,
    val verificationUrl: String,
    val expiresInSeconds: Long,
)

/** Why a Google call failed. Each value has one notice in [GoogleNotice]. */
enum class GoogleFailure { Denied, Expired, Offline, Unknown }

/** A failed Google call. The ViewModel reads [failure] and shows its notice. */
class GoogleCallFailed(
    val failure: GoogleFailure,
    cause: Throwable? = null,
) : Exception(failure.name, cause)

/** Thrown by [GoogleGateway.completeSignIn] after [GoogleGateway.cancelSignIn] was called. */
class GoogleCancelled : Exception()

/**
 * Google calls. Every call blocks, so callers run it off the main thread. A failed call throws
 * [GoogleCallFailed].
 */
interface GoogleGateway {
    /** Whether Google is available and whether an account is signed in. */
    fun status(): GoogleStatus

    /** Starts the device sign-in and returns the code to show. */
    fun startSignIn(): GoogleCode

    /**
     * Blocks until the person finishes in the browser. Returns the account address, or null when
     * Google gave none. Throws [GoogleCancelled] when [cancelSignIn] was called.
     */
    fun completeSignIn(): String?

    /** Stops a sign-in that is waiting for the person. */
    fun cancelSignIn()

    /** Signs out and asks Google to end access. Returns true when Google confirmed it. */
    fun disconnect(): Boolean
}
