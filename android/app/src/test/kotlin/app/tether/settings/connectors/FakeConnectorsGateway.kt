package app.tether.settings.connectors

/**
 * A scripted [ConnectorsGateway]. It records each call, and fails a call when the matching failure
 * is set. A saved token makes the bot configured, and a clear removes everything, as the core does.
 */
class FakeConnectorsGateway(
    var current: ConnectorStatus = unsetStatus(),
    var offer: PairingOffer = PairingOffer(code = "492817", openUntilMs = 0L),
    var botName: String = "tether_bot",
) : ConnectorsGateway {
    var statusFailure: ConnectorFailure? = null
    var saveFailure: ConnectorFailure? = null
    var pairFailure: ConnectorFailure? = null
    var unpairFailure: ConnectorFailure? = null
    var clearFailure: ConnectorFailure? = null
    var serviceFailure: ConnectorFailure? = null

    val savedTokens = mutableListOf<String>()
    val unpaired = mutableListOf<String>()
    val serviceCalls = mutableListOf<Boolean>()
    var pairCalls = 0
    var clearCalls = 0

    override fun status(): ConnectorStatus {
        statusFailure?.let { throw ConnectorCallFailed(it) }
        return current
    }

    override fun saveToken(token: String): String {
        saveFailure?.let { throw ConnectorCallFailed(it) }
        savedTokens += token
        current = current.copy(configured = true, botName = botName)
        return botName
    }

    override fun startPairing(): PairingOffer {
        pairFailure?.let { throw ConnectorCallFailed(it) }
        pairCalls++
        return offer
    }

    override fun unpair(chatId: String) {
        unpairFailure?.let { throw ConnectorCallFailed(it) }
        unpaired += chatId
        current = current.copy(linkedChats = current.linkedChats.filterNot { it.chatId == chatId })
    }

    override fun clear() {
        clearFailure?.let { throw ConnectorCallFailed(it) }
        clearCalls++
        current = unsetStatus()
    }

    override fun setServiceOn(on: Boolean) {
        serviceFailure?.let { throw ConnectorCallFailed(it) }
        serviceCalls += on
        current = current.copy(serviceOn = on)
    }

    companion object {
        /** A status with no token, no chats, and the service off. */
        fun unsetStatus(): ConnectorStatus =
            ConnectorStatus(
                configured = false,
                botName = null,
                linkedChats = emptyList(),
                pairingOpenUntilMs = null,
                lastPollMs = null,
                lastError = null,
                serviceOn = false,
            )

        /** A configured status with one paired chat and the service on. */
        fun pairedStatus(): ConnectorStatus =
            ConnectorStatus(
                configured = true,
                botName = "tether_bot",
                linkedChats = listOf(LinkedChat("1001", "Blair", pairedAtMs = 0L)),
                pairingOpenUntilMs = null,
                lastPollMs = null,
                lastError = null,
                serviceOn = true,
            )
    }
}
