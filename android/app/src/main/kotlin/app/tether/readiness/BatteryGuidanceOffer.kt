package app.tether.readiness

import android.content.Context
import android.os.PowerManager
import androidx.core.content.edit

const val LONG_RUN_GUIDANCE_THRESHOLD_MS = 30L * 60L * 1_000L

/** Returns true when a completed turn meets the long-run threshold. */
fun isLongRun(durationMs: Long): Boolean = durationMs >= LONG_RUN_GUIDANCE_THRESHOLD_MS

/** Stores the one-time post-run offer without adding another setting to the core contract. */
class BatteryGuidanceOfferStore(
    context: Context,
) {
    private val appContext = context.applicationContext
    private val preferences =
        appContext.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

    fun shouldOffer(
        startedAtMs: Long,
        finishedAtMs: Long,
    ): Boolean =
        !preferences.getBoolean(SHOWN, false) &&
            isLongRun(finishedAtMs - startedAtMs) &&
            appContext
                .getSystemService(PowerManager::class.java)
                ?.isIgnoringBatteryOptimizations(appContext.packageName) != true

    fun markShown() {
        preferences.edit { putBoolean(SHOWN, true) }
    }

    private companion object {
        const val PREFERENCES = "battery_guidance"
        const val SHOWN = "post_run_offer_shown"
    }
}
