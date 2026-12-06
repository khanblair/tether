package app.tether.settings.connectors

import android.content.Context
import androidx.core.content.edit
import app.tether.connectorplatform.ConnectorService
import app.tether.core.generated.ConnectorErrorKindView
import app.tether.core.generated.ConnectorRuntime
import app.tether.core.generated.ConnectorRuntimeException
import app.tether.core.generated.ConnectorStatusView
import app.tether.core.generated.LinkedChatView

/**
 * The real [ConnectorsGateway] over the core [ConnectorRuntime]. It also keeps the person's
 * choice to run the connector service, and starts or stops the service to match.
 */
class CoreConnectorsGateway(
    private val context: Context,
    lazyRuntime: Lazy<ConnectorRuntime>,
    private val now: () -> Long = System::currentTimeMillis,
) : ConnectorsGateway {
    private val runtime: ConnectorRuntime by lazyRuntime
    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    override fun status(): TelegramStatus = guard { runtime.status().toStatus(serviceOn()) }

    override fun saveToken(token: String): String = guard { runtime.telegramSaveToken(token).name }

    override fun startPairing(): PairingOffer =
        guard {
            val code = runtime.startPairing()
            val until = runtime.status().pairingOpenUntilMs ?: (now() + DEFAULT_PAIRING_MS)
            PairingOffer(code, until)
        }

    override fun unpair(chatId: String) = guard { runtime.unpair(chatId) }

    override fun clear() {
        setServiceOn(false)
        guard { runtime.telegramClear() }
    }

    override fun setServiceOn(on: Boolean) {
        prefs.edit { putBoolean(SERVICE_ON, on) }
        if (on) ConnectorService.start(context) else ConnectorService.stop(context)
    }

    /** Starts the service after an app start when the person left it on and it can work. */
    fun restore() {
        val status = runCatching { runtime.status() }.getOrNull() ?: return
        if (serviceOn() && status.configured && status.linkedChats.isNotEmpty()) {
            ConnectorService.start(context)
        }
    }

    private fun serviceOn(): Boolean = prefs.getBoolean(SERVICE_ON, false)

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (error: ConnectorRuntimeException) {
            throw ConnectorCallFailed(error.toFailure(), error)
        }

    private companion object {
        const val FILE = "connectors"
        const val SERVICE_ON = "telegram_service_on"
        const val DEFAULT_PAIRING_MS = 10 * 60 * 1_000L
    }
}

internal fun ConnectorStatusView.toStatus(serviceOn: Boolean): TelegramStatus =
    TelegramStatus(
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
