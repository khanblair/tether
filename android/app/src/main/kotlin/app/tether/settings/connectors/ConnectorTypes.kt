package app.tether.settings.connectors

/**
 * A chat connector as the core reports it. [botName] is null until a token is saved.
 * [pairingOpenUntilMs] is the end of a pairing window the core has open, or null when none is.
 * [lastPollMs] is the time of the last poll, or null before the first one. [serviceOn] is true
 * when the person switched the connector service on.
 */
data class ConnectorStatus(
    val configured: Boolean,
    val botName: String?,
    val linkedChats: List<LinkedChat>,
    val pairingOpenUntilMs: Long?,
    val lastPollMs: Long?,
    val lastError: ConnectorFailure?,
    val serviceOn: Boolean,
)

/** The chat connectors Tether runs. Each one has its own words in [ChatConnectorKind.strings]. */
enum class ChatConnectorKind {
    Telegram,
    Discord,
}

/** A private chat that the person paired with the bot. [label] is the chat's display name. */
data class LinkedChat(
    val chatId: String,
    val label: String,
    val pairedAtMs: Long,
)

/** A six-digit pairing code and the time its window closes. */
data class PairingOffer(
    val code: String,
    val openUntilMs: Long,
)

/** Why a connector call failed. Each value has one sentence in [ConnectorText]. */
enum class ConnectorFailure {
    /** The bot token was rejected. */
    BadToken,

    /** There is no network. */
    Offline,

    /** Another program is polling this bot. */
    Conflict,

    /** Pairing is locked after too many wrong codes. */
    Busy,

    /** Any other failure. */
    Unknown,
}

/** A failed gateway call. The ViewModel reads [failure] and shows its sentence. */
class ConnectorCallFailed(
    val failure: ConnectorFailure,
    cause: Throwable? = null,
) : Exception(failure.name, cause)
