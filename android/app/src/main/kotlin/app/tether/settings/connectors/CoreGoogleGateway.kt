package app.tether.settings.connectors

import app.tether.core.generated.GoogleRuntime
import app.tether.core.generated.GoogleRuntimeException

/**
 * The real [GoogleGateway] over the core [GoogleRuntime]. The runtime keeps the device code and
 * the tokens, so none of them reach the screen or the logs.
 */
class CoreGoogleGateway(
    lazyRuntime: Lazy<GoogleRuntime>,
) : GoogleGateway {
    private val runtime: GoogleRuntime by lazyRuntime

    override fun status(): GoogleStatus =
        guard {
            val view = runtime.status()
            GoogleStatus(view.available, view.signedIn, view.account)
        }

    override fun startSignIn(): GoogleCode =
        guard {
            val view = runtime.startSignIn()
            GoogleCode(view.userCode, view.verificationUrl, view.expiresInSeconds.toLong())
        }

    override fun completeSignIn(): String? = guard { runtime.completeSignIn().account }

    override fun cancelSignIn() = guard { runtime.cancelSignIn() }

    override fun disconnect(): Boolean = guard { runtime.disconnect() }

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (error: GoogleRuntimeException) {
            throw error.toCallError()
        }
}

/** The error the screen's state holds for a core failure. A cancel has its own type. */
internal fun GoogleRuntimeException.toCallError(): Exception =
    when (this) {
        is GoogleRuntimeException.Cancelled -> GoogleCancelled()
        is GoogleRuntimeException.SignInDenied -> GoogleCallFailed(GoogleFailure.Denied, this)
        is GoogleRuntimeException.SignInExpired -> GoogleCallFailed(GoogleFailure.Expired, this)
        is GoogleRuntimeException.NoNetwork -> GoogleCallFailed(GoogleFailure.Offline, this)
        else -> GoogleCallFailed(GoogleFailure.Unknown, this)
    }
