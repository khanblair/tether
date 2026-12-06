package app.tether.di

import android.content.Context
import app.tether.connectorplatform.ConnectorBackend
import app.tether.connectorplatform.CoreConnectorBackend
import app.tether.core.generated.ConnectorRuntime
import app.tether.core.generated.SecretVault
import app.tether.settings.connectors.ChatConnectorKind
import app.tether.settings.connectors.CoreConnectorsGateway

/**
 * The pieces of one chat connector that share one core runtime. Each kind has its own runtime, and
 * both share the database file and the vault. The runtime opens on first use, off the main thread.
 */
internal class ConnectorWiring(
    context: Context,
    kind: ChatConnectorKind,
    databasePath: String,
    vault: SecretVault,
) {
    private val runtime: Lazy<ConnectorRuntime> =
        lazy {
            when (kind) {
                ChatConnectorKind.Telegram -> ConnectorRuntime(databasePath, vault)
                ChatConnectorKind.Discord -> ConnectorRuntime.discord(databasePath, vault)
            }
        }

    /** The connector screens' calls, and the switch for the connector service. */
    val gateway: CoreConnectorsGateway = CoreConnectorsGateway(context, kind, runtime)

    /** The connector service's calls to the core runtime. */
    val backend: ConnectorBackend = CoreConnectorBackend(runtime)

    companion object {
        fun telegram(
            context: Context,
            databasePath: String,
            vault: SecretVault,
        ) = ConnectorWiring(context, ChatConnectorKind.Telegram, databasePath, vault)

        fun discord(
            context: Context,
            databasePath: String,
            vault: SecretVault,
        ) = ConnectorWiring(context, ChatConnectorKind.Discord, databasePath, vault)
    }
}

/**
 * Every connector the app can run: the two chat services and Google. Each part builds on first
 * use, so a connector the person never opens costs nothing.
 */
internal class ConnectorSuite(
    context: Context,
    databasePath: String,
    vault: SecretVault,
) {
    /** The Telegram runtime, its screens' gateway, and the service backend. */
    val telegram: ConnectorWiring by lazy { ConnectorWiring.telegram(context, databasePath, vault) }

    /** The same pieces for Discord. */
    val discord: ConnectorWiring by lazy { ConnectorWiring.discord(context, databasePath, vault) }

    /** Google sign-in and the client settings for the session tools. */
    val google: GoogleWiring by lazy { GoogleWiring(context, vault) }

    /** Starts the service for each chat connector left on. Call it off the main thread. */
    fun restore() {
        telegram.gateway.restore()
        discord.gateway.restore()
    }
}

/** The wiring of [kind]. */
internal fun AppModule.connectorWiring(kind: ChatConnectorKind): ConnectorWiring =
    when (kind) {
        ChatConnectorKind.Telegram -> connectors.telegram
        ChatConnectorKind.Discord -> connectors.discord
    }
