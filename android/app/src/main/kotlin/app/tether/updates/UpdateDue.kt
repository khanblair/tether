package app.tether.updates

/** A background check is due again after this long without a finished one. */
internal const val CHECK_INTERVAL_MS = 6L * 60L * 60L * 1000L

/**
 * True when a background check should run now. It is due when the last finished check is older
 * than [CHECK_INTERVAL_MS], or when no check ever finished. It is also due when an earlier launch
 * found a newer version that the person has not closed and this launch holds no release yet, so
 * the update prompt can open from the notes the check brings. Reads the [store], so call it off
 * the main thread.
 */
internal fun checkDue(
    store: UpdateStore,
    currentVersion: String,
    nowMs: Long,
    holdsRelease: Boolean,
): Boolean {
    val last = store.lastCheckMs()
    if (last == null || nowMs - last >= CHECK_INTERVAL_MS) return true
    val known = store.availableVersion()
    return !holdsRelease &&
        known != null &&
        isNewerVersion(known, currentVersion) &&
        known != store.dismissedPromptVersion()
}
