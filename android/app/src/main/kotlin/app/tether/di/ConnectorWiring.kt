package app.tether.di

import android.content.Context
import app.tether.connectorplatform.ConnectorBackend
import app.tether.connectorplatform.CoreConnectorBackend
import app.tether.core.generated.ConnectorRuntime
import app.tether.core.generated.SecretVault
import app.tether.settings.connectors.CoreConnectorsGateway

/**
 * The chat connector pieces that share one core runtime. The runtime opens on first use, off the
 * main thread.
 */
internal class ConnectorWiring(
    context: Context,
    databasePath: String,
    vault: SecretVault,
) {
    private val runtime: Lazy<ConnectorRuntime> = lazy { ConnectorRuntime(databasePath, vault) }

    /** The connector screens' calls, and the switch for the connector service. */
    val gateway: CoreConnectorsGateway = CoreConnectorsGateway(context, runtime)

    /** The connector service's calls to the core runtime. */
    val backend: ConnectorBackend = CoreConnectorBackend(runtime)
}
