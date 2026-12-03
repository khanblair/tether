package app.tether.home

import app.tether.storage.backup.RestoreStartOutcome

/** Reads the one start-time restore outcome for Home. */
fun interface RestoreStartReader {
    fun take(): RestoreStartOutcome?
}
