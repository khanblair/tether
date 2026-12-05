package app.tether.readiness

import android.content.Context
import android.os.Build
import androidx.core.content.edit

/** Stores the one-time battery offer. Shown, opened, and dismissed all count as done. */
class BatteryGuidanceOfferStore(
    context: Context,
) {
    private val appContext = context.applicationContext
    private val preferences =
        appContext.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
    private val exemption = AndroidBatteryStateSource(appContext)

    /** The device family from the per-OEM table, or Generic when the maker is not in it. */
    val oem: OemBatteryKind = oemBatteryGuide(Build.MANUFACTURER, Build.BRAND).kind

    /** True once the offer was shown, or when the app is already exempt. */
    fun isOfferDone(): Boolean = preferences.getBoolean(SHOWN, false) || exemption.isExempt()

    fun markShown() {
        preferences.edit { putBoolean(SHOWN, true) }
    }

    private companion object {
        const val PREFERENCES = "battery_guidance"
        const val SHOWN = "post_run_offer_shown"
    }
}

/**
 * Shows the offer when [shouldShowBatteryOffer] allows it, and records it as shown.
 * Call it on each send ([turnStarting] true) and on each core event, with how long the turn has
 * run ([runningForMs], see [runningForMs]).
 */
fun offerBatteryGuidanceIfDue(
    store: BatteryGuidanceOfferStore,
    turnStarting: Boolean,
    runningForMs: Long,
    onOffer: () -> Unit,
) {
    // Most events fire this with nothing due: skip the power service call in that case.
    if (!turnStarting && runningForMs < BATTERY_OFFER_RUN_MS) return
    val due =
        shouldShowBatteryOffer(
            oem = store.oem,
            alreadyOffered = store.isOfferDone(),
            turnStarting = turnStarting,
            runningForMs = runningForMs,
        )
    if (due) {
        store.markShown()
        onOffer()
    }
}
