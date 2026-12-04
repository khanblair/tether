package app.tether.di

import android.content.Context
import app.tether.core.generated.BackupRuntimeException
import app.tether.core.generated.InternalException
import app.tether.core.generated.applyPendingRestore
import app.tether.storage.backup.BackupFailure
import app.tether.storage.backup.RestoreApplied
import app.tether.storage.backup.RestoreStartHolder
import app.tether.storage.backup.RestoreStartOutcome
import app.tether.storage.backup.failure
import app.tether.storage.backup.runRestoreAtStart
import app.tether.storage.toLongClamped

/**
 * Applies a staged restore before the database opens. Call it first in the application start,
 * before any call that opens tether.db. The outcome is kept in the returned holder for Home.
 */
internal fun restoreAtStart(
    context: Context,
    holder: RestoreStartHolder,
): RestoreStartOutcome =
    runRestoreAtStart(
        dataRoot = context.filesDir.absolutePath,
        holder = holder,
        apply = ::applyPendingRestoreAtStart,
    )

/** The core call that applies a staged restore, with its errors turned into an outcome. */
internal fun applyPendingRestoreAtStart(dataRoot: String): RestoreStartOutcome =
    try {
        val outcome = applyPendingRestore(dataRoot)
        if (outcome.applied) {
            RestoreStartOutcome.Restored(
                RestoreApplied(
                    recovered = outcome.recovered,
                    projectCount = outcome.projectCount.toLongClamped(),
                ),
            )
        } else {
            RestoreStartOutcome.NothingPending
        }
    } catch (error: BackupRuntimeException) {
        RestoreStartOutcome.Failed(error.failure())
    } catch (error: InternalException) {
        RestoreStartOutcome.Failed(failureOf(error))
    }

private fun failureOf(error: Throwable): BackupFailure =
    (error as? BackupRuntimeException)?.failure() ?: BackupFailure.Other
