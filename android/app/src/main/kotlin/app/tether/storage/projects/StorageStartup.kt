package app.tether.storage.projects

import app.tether.di.AppModule
import app.tether.di.runQuietly
import app.tether.storage.StorageGateway

/**
 * The cleanup that runs at app start, off the main thread: finish the deletes a killed app left
 * behind, then apply the retention choices. Each step runs on its own, so a failed step does not
 * stop the next one, and a failure never crashes the app.
 */
object StorageStartup {
    /** Runs both steps. [onFailure] gets each failure; the default ignores it. */
    fun run(
        gateway: StorageGateway,
        nowMs: Long,
        onFailure: (Exception) -> Unit = {},
    ) {
        runQuietly({ gateway.finishPendingDeletes() }, onFailure)
        runQuietly({ gateway.applyRetention(nowMs) }, onFailure)
    }
}

/** Removes the Rewind snapshots that no checkpoint uses any more. A failure is ignored. */
fun pruneRewindQuietly(
    gateway: StorageGateway,
    onFailure: (Exception) -> Unit = {},
) {
    runQuietly({ gateway.pruneUnusedRewindData() }, onFailure)
}

/**
 * Prunes the Rewind snapshots after a session delete. It runs in the app scope, so leaving the
 * session screen cannot cancel it.
 */
fun pruneRewindAfterSessionDelete(module: AppModule) {
    module.launchInBackground { pruneRewindQuietly(module.storageGateway) }
}
