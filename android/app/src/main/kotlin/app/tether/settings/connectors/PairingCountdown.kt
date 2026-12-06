package app.tether.settings.connectors

private const val MS_PER_SECOND = 1_000L
private const val SECONDS_PER_MINUTE = 60L

/**
 * The time left in a pairing window, as "9:41": minutes, a colon, and two-digit seconds. The
 * remaining time rounds up to the next whole second, so the count ends on "0:01", not "0:00".
 * Returns null when the window has closed at [nowMs].
 */
fun pairingCountdown(
    openUntilMs: Long,
    nowMs: Long,
): String? {
    val remainingMs = openUntilMs - nowMs
    if (remainingMs <= 0L) return null
    val seconds = (remainingMs + MS_PER_SECOND - 1) / MS_PER_SECOND
    val minutes = seconds / SECONDS_PER_MINUTE
    val rest = seconds % SECONDS_PER_MINUTE
    return "$minutes:${rest.toString().padStart(2, '0')}"
}
