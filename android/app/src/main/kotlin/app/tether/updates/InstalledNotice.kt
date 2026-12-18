package app.tether.updates

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import app.tether.MainActivity
import app.tether.R
import app.tether.platform.postIfAllowed

/** The channel of the notice that tells the person an update is installed. */
const val UPDATE_CHANNEL_ID = "app_updates"

/** Above the approval ids and below the finished-run ids, so it never replaces another notice. */
private const val NOTICE_ID = 49_999

/** A restart within this time of the hand-over to Android is the update Tether asked for. */
internal const val INSTALL_WINDOW_MS = 30L * 60L * 1000L

/**
 * True when a restart after [markedAt] belongs to an update that Tether handed to the system
 * installer. A missing mark, a mark from the future, or an old one is not.
 */
internal fun installIsRecent(
    markedAt: Long?,
    now: Long,
): Boolean = markedAt != null && now - markedAt in 0..INSTALL_WINDOW_MS

/**
 * Remembers that Tether handed an update to the system installer. Android ends the app while it
 * installs, so the new version reads this mark on its first start and tells the person it is done.
 */
class InstallMarker(
    context: Context,
) {
    private val prefs = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    /** Saves that an install was handed over at [now]. */
    fun mark(now: Long) {
        prefs.edit { putLong(MARKED_AT, now) }
    }

    /** Forgets the mark, for an install that did not go through. */
    fun clear() {
        prefs.edit { remove(MARKED_AT) }
    }

    /** True once for a recent mark, and removes it either way. */
    fun take(now: Long): Boolean {
        val markedAt = if (prefs.contains(MARKED_AT)) prefs.getLong(MARKED_AT, 0L) else null
        clear()
        return installIsRecent(markedAt, now)
    }

    private companion object {
        const val FILE = "update_install"
        const val MARKED_AT = "marked_at"
    }
}

/**
 * Runs when Android has replaced this app with a new version. It shows the "Tether is updated"
 * notice when the replacement is the update that Tether handed to the installer, and nothing for
 * an update from another source.
 */
class UpdateInstalledReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        if (intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (!InstallMarker(context).take(System.currentTimeMillis())) return
        installedVersion(context)?.let { showNotice(context, it) }
    }

    private fun showNotice(
        context: Context,
        version: String,
    ) {
        val open =
            PendingIntent.getActivity(
                context,
                NOTICE_ID,
                Intent(context, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        val notice =
            NotificationCompat
                .Builder(context, UPDATE_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(context.getString(R.string.updates_notice_installed_title))
                .setContentText(context.getString(R.string.updates_notice_installed_body, version))
                .setContentIntent(open)
                .setAutoCancel(true)
                .setCategory(NotificationCompat.CATEGORY_STATUS)
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .build()
        postIfAllowed(context, NOTICE_ID, notice)
    }

    private fun installedVersion(context: Context): String? =
        try {
            context.packageManager
                .getPackageInfo(context.packageName, 0)
                .versionName
        } catch (_: PackageManager.NameNotFoundException) {
            null
        }
}
