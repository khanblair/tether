package app.tether.settings.connectors

/** The body of the Google screen. [SignedOut] and [SignedIn] carry a notice when one is due. */
sealed interface GoogleScreenState {
    /** The first read has not returned yet. */
    data object Loading : GoogleScreenState

    /** The read failed and nothing is loaded. Retry is offered. */
    data class Failed(
        val failure: GoogleFailure,
    ) : GoogleScreenState

    /** Google sign-in is not built into this build. */
    data object NotAvailable : GoogleScreenState

    /** No account is signed in. [notice] says why the last attempt ended, if it did. */
    data class SignedOut(
        val notice: GoogleNotice?,
    ) : GoogleScreenState

    /** A sign-in waits for the person. [code] is the code to type on the Google page. */
    data class SigningIn(
        val code: GoogleCode,
        val openedAtMs: Long,
    ) : GoogleScreenState

    /** An account is signed in. [account] is null when Google gave no address. */
    data class SignedIn(
        val account: String?,
        val notice: GoogleNotice?,
    ) : GoogleScreenState
}

/** A one-line reason shown on the Google screen. Each value has one sentence in [GoogleText]. */
enum class GoogleNotice { Denied, Expired, Offline, Unknown, DisconnectUnconfirmed }

/**
 * The whole state of the Google screen. [screen] is the body. [confirmingDisconnect] opens the
 * disconnect confirmation, and nothing is signed out until the person confirms.
 */
data class GoogleUiState(
    val screen: GoogleScreenState = GoogleScreenState.Loading,
    val confirmingDisconnect: Boolean = false,
)
