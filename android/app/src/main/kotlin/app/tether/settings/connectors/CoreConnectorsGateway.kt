package app.tether.settings.connectors

import android.content.Context
import app.tether.connectorplatform.ConnectorService
import app.tether.connectorplatform.ConnectorSwitch
import app.tether.core.generated.ConnectorErrorKindView
import app.tether.core.generated.ConnectorRuntime
import app.tether.core.generated.ConnectorRuntimeException
import app.tether.core.generated.ConnectorStatusView
import app.tether.core.generated.LinkedChatView

/**
 * The real [ConnectorsGateway] for one [kind] over the core [ConnectorRuntime]. It also keeps the
 * person's choice to run the connector, and starts or stops the service to match.
 */
class CoreConnectorsGateway(
    private val context: Context,
    private val kind: ChatConnectorKind,
    lazyRuntime: Lazy<ConnectorRuntime>,
    private val now: () -> Long = System::currentTimeMillis,
) : ConnectorsGateway {
    private val runtime: ConnectorRuntime by lazyRuntime

    override fun status(): ConnectorStatus = guard { runtime.status().toStatus(serviceOn()) }

    override fun saveToken(token: String): String = guard { runtime.saveToken(token).name }

    override fun startPairing(): PairingOffer =
        guard {
            val code = runtime.startPairing()
            val until = runtime.status().pairingOpenUntilMs ?: (now() + DEFAULT_PAIRING_MS)
            PairingOffer(code, until)
        }

    override fun unpair(chatId: String) = guard { runtime.unpair(chatId) }

    override fun clear() {
        setServiceOn(false)
        guard { runtime.clear() }
    }

    override fun setServiceOn(on: Boolean) {
        ConnectorSwitch.set(context, kind, on)
        ConnectorService.sync(context)
    }

    /** Starts the service after an app start when the person left it on and it can work. */
    fun restore() {
        val status = runCatching { runtime.status() }.getOrNull() ?: return
        if (serviceOn() && status.configured && status.linkedChats.isNotEmpty()) {
            ConnectorService.start(context)
        }
    }

    private fun serviceOn(): Boolean = ConnectorSwitch.isOn(context, kind)

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (error: ConnectorRuntimeException) {
            throw ConnectorCallFailed(error.toFailure(), error)
        }

    private companion object {
        const val DEFAULT_PAIRING_MS = 10 * 60 * 1_000L
    }
}

internal fun ConnectorStatusView.toStatus(serviceOn: Boolean): ConnectorStatus =
    ConnectorStatus(
        configured = configured,
        botName = botName,
        linkedChats = linkedChats.map(LinkedChatView::toChat),
        pairingOpenUntilMs = pairingOpenUntilMs,
        lastPollMs = lastPollMs,
        lastError = lastErrorKind?.toFailure(),
        serviceOn = serviceOn,
    )

private fun LinkedChatView.toChat() = LinkedChat(chatId, label, pairedAtMs)

internal fun ConnectorErrorKindView.toFailure(): ConnectorFailure =
    when (this) {
        ConnectorErrorKindView.BAD_TOKEN -> ConnectorFailure.BadToken
        ConnectorErrorKindView.CONFLICT -> ConnectorFailure.Conflict
        ConnectorErrorKindView.NO_NETWORK -> ConnectorFailure.Offline
        ConnectorErrorKindView.OTHER -> ConnectorFailure.Unknown
    }

internal fun ConnectorRuntimeException.toFailure(): ConnectorFailure =
    when (this) {
        is ConnectorRuntimeException.InvalidCredentials -> ConnectorFailure.BadToken
        is ConnectorRuntimeException.Conflict -> ConnectorFailure.Conflict
        is ConnectorRuntimeException.NoNetwork -> ConnectorFailure.Offline
        else -> ConnectorFailure.Unknown
    }
