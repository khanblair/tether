package app.tether.storage.resources

import app.tether.core.generated.InternalException
import app.tether.core.generated.ResourceUsageView
import app.tether.core.generated.appResourceUsage
import app.tether.storage.toLongClamped

/**
 * What the app uses right now. The process numbers are null when the phone does not expose
 * them (no /proc). [dataBytes], [cacheBytes] and [databaseBytes] are folder sizes. [truncated]
 * is true when a folder walk stopped at its time budget, so the sizes are partial.
 */
data class AppResources(
    val rssBytes: Long?,
    val peakRssBytes: Long?,
    val cpuTimeMs: Long?,
    val threadCount: Long?,
    val dataBytes: Long,
    val cacheBytes: Long,
    val databaseBytes: Long,
    val truncated: Boolean,
)

/** The read failed. The screen shows "Unavailable" for every number. */
class ResourceReadException(
    cause: Throwable,
) : Exception("The resource readout failed.", cause)

/** Reads the app's resource use. Call it off the main thread: it walks the app folders. */
interface ResourceGateway {
    /** The current readout. Throws [ResourceReadException] when it cannot be read. */
    fun usage(): AppResources
}

/** The core's readout over [appResourceUsage]. */
class CoreResourceGateway(
    private val dataRoot: String,
    private val cacheRoot: String,
) : ResourceGateway {
    override fun usage(): AppResources =
        try {
            appResourceUsage(dataRoot, cacheRoot).toPlain()
        } catch (error: InternalException) {
            throw ResourceReadException(error)
        }
}

private fun ResourceUsageView.toPlain(): AppResources {
    val process = procAvailable
    return AppResources(
        rssBytes = if (process) rssBytes.toLongClamped() else null,
        peakRssBytes = if (process) peakRssBytes.toLongClamped() else null,
        cpuTimeMs = if (process) cpuTimeMs.toLongClamped() else null,
        threadCount = if (process) threadCount.toLongClamped() else null,
        dataBytes = dataBytes.toLongClamped(),
        cacheBytes = cacheBytes.toLongClamped(),
        databaseBytes = databaseBytes.toLongClamped(),
        truncated = truncated,
    )
}
