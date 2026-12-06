package app.tether.settings.connectors

/** The body of the Telegram screen: loading, a failed read, or the loaded status. */
sealed interface TelegramScreenState {
    /** The first read has not returned yet. */
    data object Loading : TelegramScreenState

    /** The read failed and nothing is loaded. Retry is offered. */
    data class Failed(
        val failure: ConnectorFailure,
    ) : TelegramScreenState

    /** The loaded status. */
    data class Content(
        val status: TelegramStatus,
    ) : TelegramScreenState
}

/**
 * The whole Telegram screen state.
 *
 * [tokenText] is what the person typed in the token field. It is never logged, and it clears after
 * a good save. [tokenEmpty] is set when Test and save ran on an empty field. [saving] is true while
 * the token check runs. [busy] is true while pairing, unpairing, removing, or the service switch
 * runs. [pairing] is the open code, and [pairingExpired] is set once its window closed.
 * [confirmingClear] opens the remove confirmation. [failure] keeps the reason of the last failed
 * action, and the old state stays on screen. [nowMs] is the clock the countdown and the poll time
 * read.
 */
data class TelegramUiState(
    val screen: TelegramScreenState = TelegramScreenState.Loading,
    val tokenText: String = "",
    val tokenEmpty: Boolean = false,
    val saving: Boolean = false,
    val busy: Boolean = false,
    val pairing: PairingOffer? = null,
    val pairingExpired: Boolean = false,
    val confirmingClear: Boolean = false,
    val failure: ConnectorFailure? = null,
    val nowMs: Long = 0L,
)
