package app.tether.readiness

/** A running turn that reaches this age offers the battery guidance, on any device. */
const val BATTERY_OFFER_RUN_MS = 2L * 60L * 1_000L

/**
 * Decides whether the one-time battery offer shows now.
 *
 * The offer shows once. It never shows again when it was already shown, opened, or
 * dismissed, or when the app is exempt ([alreadyOffered]). It shows at the first send
 * when the maker is known to stop background work, or once a turn has run for
 * [BATTERY_OFFER_RUN_MS], whichever comes first.
 *
 * @param oem the device family from the per-OEM table, or null when the maker is not in it.
 * @param alreadyOffered true when the offer was shown before or the app is exempt.
 * @param turnStarting true on the send that starts a turn.
 * @param runningForMs how long the current turn has run, or 0 when no turn runs.
 */
fun shouldShowBatteryOffer(
    oem: OemBatteryKind?,
    alreadyOffered: Boolean,
    turnStarting: Boolean,
    runningForMs: Long,
): Boolean {
    if (alreadyOffered) return false
    val knownMaker = oem != null && oem != OemBatteryKind.Generic
    return (turnStarting && knownMaker) || runningForMs >= BATTERY_OFFER_RUN_MS
}

/** How long a turn has run: 0 when no turn runs or when it has no start time. */
fun runningForMs(
    running: Boolean,
    startedAtMs: Long,
    nowMs: Long,
): Long = if (running && startedAtMs > 0L) nowMs - startedAtMs else 0L
