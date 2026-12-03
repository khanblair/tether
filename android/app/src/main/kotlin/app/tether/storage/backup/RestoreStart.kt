package app.tether.storage.backup

/** What applying a pending restore at app start did. */
sealed interface RestoreStartOutcome {
    /** No restore was staged. Nothing changed and no banner shows. */
    data object NothingPending : RestoreStartOutcome

    /** The staged restore replaced the data. */
    data class Restored(
        val applied: RestoreApplied,
    ) : RestoreStartOutcome

    /** The staged restore could not be applied. The data is unchanged. */
    data class Failed(
        val failure: BackupFailure,
    ) : RestoreStartOutcome
}

/** The one-time banner on Home after a start-time restore. */
sealed interface RestoreBanner {
    /** "Restore finished". */
    data object Finished : RestoreBanner

    /** "Restore failed: <reason>. Your data is unchanged." */
    data class Failed(
        val failure: BackupFailure,
    ) : RestoreBanner
}

/** Keeps the start outcome until the Home screen reads it once. */
class RestoreStartHolder {
    private var pending: RestoreStartOutcome? = null

    /** Stores the outcome, replacing an earlier one that was not read. */
    @Synchronized
    fun publish(outcome: RestoreStartOutcome) {
        pending = outcome
    }

    /** Returns the stored outcome once, then clears it. Null when none is stored. */
    @Synchronized
    fun take(): RestoreStartOutcome? {
        val outcome = pending
        pending = null
        return outcome
    }
}

/** The banner for an outcome. [RestoreStartOutcome.NothingPending] has none. */
fun restoreBannerFor(outcome: RestoreStartOutcome): RestoreBanner? =
    when (outcome) {
        is RestoreStartOutcome.NothingPending -> null
        is RestoreStartOutcome.Restored -> RestoreBanner.Finished
        is RestoreStartOutcome.Failed -> RestoreBanner.Failed(outcome.failure)
    }

/**
 * Applies a pending restore through [apply] and keeps the outcome in [holder]. The caller passes
 * the core call, so tests can pass a fake that returns each outcome.
 */
fun runRestoreAtStart(
    dataRoot: String,
    holder: RestoreStartHolder,
    apply: (String) -> RestoreStartOutcome,
): RestoreStartOutcome {
    val outcome = apply(dataRoot)
    holder.publish(outcome)
    return outcome
}
