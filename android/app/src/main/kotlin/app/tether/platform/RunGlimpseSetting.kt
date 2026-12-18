package app.tether.platform

import android.content.Context
import androidx.core.content.edit

/**
 * Whether a finished-run notice shows a glimpse of what the run did. It is on until the person
 * turns it off. With it off, the notice says only that a run finished.
 */
interface RunGlimpseSetting {
    /** True when notices show a glimpse of the result. */
    fun enabled(): Boolean

    /** Turns the glimpse on or off. */
    fun save(enabled: Boolean)
}

/** The setting in a private preferences file. */
class PrefsRunGlimpseSetting(
    context: Context,
) : RunGlimpseSetting {
    private val prefs = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    override fun enabled(): Boolean = prefs.getBoolean(SHOW_GLIMPSE, true)

    override fun save(enabled: Boolean) {
        prefs.edit { putBoolean(SHOW_GLIMPSE, enabled) }
    }

    private companion object {
        const val FILE = "run_notices"
        const val SHOW_GLIMPSE = "show_glimpse"
    }
}
