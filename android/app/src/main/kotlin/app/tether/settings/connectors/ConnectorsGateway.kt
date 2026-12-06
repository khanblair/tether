package app.tether.settings.connectors

/**
 * Connector calls. Every call blocks, so callers run it off the main thread. A failed call throws
 * [ConnectorCallFailed].
 */
interface ConnectorsGateway {
    /** The Telegram connector's current state. */
    fun status(): TelegramStatus

    /** Checks [token] with Telegram and saves it. Returns the bot's name. */
    fun saveToken(token: String): String

    /** Opens a pairing window and returns the six-digit code to send to the bot. */
    fun startPairing(): PairingOffer

    /** Removes the link to [chatId]. */
    fun unpair(chatId: String)

    /** Removes the bot token and every linked chat. */
    fun clear()

    /** Turns the connector service on or off. */
    fun setServiceOn(on: Boolean)
}
