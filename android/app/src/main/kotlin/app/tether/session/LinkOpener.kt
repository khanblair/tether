package app.tether.session

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import androidx.core.net.toUri
import app.tether.session.servers.ServerPreviewTarget
import app.tether.session.servers.ServerState
import java.net.URI

/**
 * Lets a screen take a tapped link before the browser does. It returns true when it handled the
 * link, so a screen that owns a running dev server can open it in the in-app preview.
 */
internal val LocalLinkOpener = staticCompositionLocalOf<(String) -> Boolean> { { false } }

private val LOCAL_HOSTS = setOf("localhost", "127.0.0.1", "0.0.0.0", "[::1]")

private const val DEFAULT_HTTP_PORT = 80

private const val LOOPBACK_HOST = "127.0.0.1"

/** The process id of a local link that no running process owns. No process has this id. */
internal const val NO_PROCESS = "no-process"

/** Only web links open. A relative path, a file path, or any other scheme never leaves the app. */
internal fun isOpenableLink(url: String): Boolean =
    url.startsWith("https://", ignoreCase = true) || url.startsWith("http://", ignoreCase = true)

/** The parsed link when it is plain http to this phone (localhost, 127.0.0.1), else null. */
private fun localUri(url: String): URI? {
    val uri = runCatching { URI(url) }.getOrNull() ?: return null
    val local = uri.scheme.equals("http", ignoreCase = true) && uri.host?.lowercase() in LOCAL_HOSTS
    return uri.takeIf { local }
}

/** The port of a plain-http link to this phone (localhost, 127.0.0.1), or null for others. */
internal fun localLinkPort(url: String): Int? = localUri(url)?.let(::portOf)

private fun portOf(uri: URI): Int = uri.port.takeIf { it > 0 } ?: DEFAULT_HTTP_PORT

/**
 * The same page on the one origin the preview allows, http://127.0.0.1 with the port. The path and
 * query stay. User info and the fragment go, because the preview blocks a request that has them.
 */
private fun loopbackUrl(
    uri: URI,
    port: Int,
): String {
    val query = uri.rawQuery?.let { "?$it" }.orEmpty()
    return "http://$LOOPBACK_HOST:$port${uri.rawPath.orEmpty()}$query"
}

/**
 * The in-app preview for a local link, or null for a link that is not local. A local link always
 * stays in the app, where the preview knows whether the server runs. The link is rewritten to the
 * loopback origin the preview allows, so localhost and 0.0.0.0 load too. When no running process
 * owns the port, the preview opens with [NO_PROCESS] and shows that the server stopped.
 */
internal fun previewForLink(
    url: String,
    servers: ServerState,
): ServerPreviewTarget.Server? {
    val uri = localUri(url) ?: return null
    val port = portOf(uri)
    val owner = servers.running.firstOrNull { it.port?.toInt() == port }
    return ServerPreviewTarget.Server(loopbackUrl(uri, port), owner?.id ?: NO_PROCESS)
}

/**
 * Opens a link to this phone (localhost) in the in-app preview and leaves every other link to the
 * browser. The function is stable across recompositions, so providing it never recomposes the
 * transcript; it reads the latest servers when a link is tapped.
 */
@Composable
internal fun rememberServerLinkOpener(
    servers: ServerState,
    open: (ServerPreviewTarget) -> Unit,
): (String) -> Boolean {
    val latestServers by rememberUpdatedState(servers)
    val latestOpen by rememberUpdatedState(open)
    return remember {
        { url -> previewForLink(url, latestServers)?.also(latestOpen) != null }
    }
}

/** The tap handler for links in a reply: the screen's opener first, then the browser. */
@Composable
internal fun rememberLinkHandler(): (String) -> Unit {
    val context = LocalContext.current
    val screenOpener = LocalLinkOpener.current
    return remember(context, screenOpener) {
        { url -> if (isOpenableLink(url) && !screenOpener(url)) openInBrowser(context, url) }
    }
}

private fun openInBrowser(
    context: Context,
    url: String,
) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
    } catch (ignored: ActivityNotFoundException) {
        // No browser is installed, so there is nothing to open.
    }
}
