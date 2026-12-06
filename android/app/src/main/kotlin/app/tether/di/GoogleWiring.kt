package app.tether.di

import android.content.Context
import app.tether.R
import app.tether.core.generated.GoogleRuntime
import app.tether.core.generated.SecretVault
import app.tether.core.generated.configureGoogle
import app.tether.settings.connectors.CoreGoogleGateway

/**
 * The pieces of Google Workspace sign-in. The OAuth client id and secret come from the build, and
 * both are blank when the build has none, so Google reports that it is not available. The runtime
 * opens on first use, off the main thread.
 */
internal class GoogleWiring(
    context: Context,
    vault: SecretVault,
) {
    private val clientId: String = context.getString(R.string.google_oauth_client_id)
    private val clientSecret: String = context.getString(R.string.google_oauth_client_secret)

    private val runtime: Lazy<GoogleRuntime> = lazy { GoogleRuntime(vault, clientId, clientSecret) }

    /** The Google screen's calls. */
    val gateway: CoreGoogleGateway = CoreGoogleGateway(runtime)

    /**
     * Gives the core the client pair for the session tools. Every session reads it when it opens,
     * so call this once at process start, before a session can open.
     */
    fun configure() = configureGoogle(clientId, clientSecret)
}
