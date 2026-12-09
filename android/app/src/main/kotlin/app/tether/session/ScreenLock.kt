package app.tether.session

import android.app.KeyguardManager
import android.content.Context

/**
 * True when the phone has a screen lock (PIN, pattern, password) or an enrolled fingerprint, so
 * the system can ask the person to confirm. A phone with neither cannot ask. Bypass then skips
 * the system check and keeps only its own confirmation sheet, so a phone without a lock can still
 * use Bypass. An unreadable answer counts as locked, which asks and fails closed.
 */
internal fun Context.hasScreenLock(): Boolean =
    getSystemService(KeyguardManager::class.java)?.isDeviceSecure ?: true
