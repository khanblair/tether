package app.tether.storage

import android.app.usage.StorageStatsManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Process
import android.os.StatFs
import android.os.storage.StorageManager
import java.io.IOException

/** The bytes the system counts for this app's own package. */
data class AppStats(
    val appBytes: Long,
    val dataBytes: Long,
    val cacheBytes: Long,
)

/** The free and total bytes of the storage that holds the app's private files. */
data class DeviceSpace(
    val freeBytes: Long,
    val totalBytes: Long,
)

/** Reads the system's numbers for the app. Null means the system did not give a number. */
interface AppStatsSource {
    /** The app's own sizes, or null when they cannot be read. */
    fun appStats(): AppStats?

    /** The free space on the device, or null when it cannot be read. */
    fun deviceSpace(): DeviceSpace?
}

/**
 * The real source. Reading the app's own package needs no special permission. Calls touch the
 * system, so run them off the main thread.
 */
class SystemAppStatsSource(
    private val context: Context,
) : AppStatsSource {
    @Suppress("SwallowedException")
    override fun appStats(): AppStats? {
        val manager = context.getSystemService(StorageStatsManager::class.java) ?: return null
        return try {
            val stats =
                manager.queryStatsForPackage(
                    StorageManager.UUID_DEFAULT,
                    context.packageName,
                    Process.myUserHandle(),
                )
            AppStats(
                appBytes = stats.appBytes,
                dataBytes = stats.dataBytes,
                cacheBytes = stats.cacheBytes,
            )
        } catch (error: SecurityException) {
            null
        } catch (error: IOException) {
            null
        } catch (error: PackageManager.NameNotFoundException) {
            null
        }
    }

    @Suppress("SwallowedException")
    override fun deviceSpace(): DeviceSpace? =
        try {
            val stat = StatFs(context.filesDir.path)
            DeviceSpace(freeBytes = stat.availableBytes, totalBytes = stat.totalBytes)
        } catch (error: IllegalArgumentException) {
            null
        }
}
