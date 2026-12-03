package app.tether.nav

import android.content.Context
import app.tether.TetherApp
import app.tether.home.RestoreStartReader

/** Connects the process-owned restore holder to the Home view model. */
internal fun restoreStartReader(context: Context): RestoreStartReader? {
    val app = context.applicationContext as? TetherApp ?: return null
    return RestoreStartReader { app.restoreStart.take() }
}
