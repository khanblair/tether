package app.tether.search

import androidx.annotation.StringRes

/**
 * One row a person can see on a settings screen, written down so search can find it. [title] is the
 * string resource the row shows. [route] is the screen that holds the row. [section] is the string
 * resource of the screen or section the row sits in, shown after "Settings >". [words] is an
 * optional string resource with extra words a person might type, for example "dark light theme".
 */
data class SettingsEntry(
    @StringRes val title: Int,
    val route: String,
    @StringRes val section: Int,
    @StringRes val words: Int? = null,
)

/** Looks up a string resource. The app passes `context::getString`; a test passes a map. */
fun interface StringLookup {
    /** The text of string resource [id]. */
    fun text(
        @StringRes id: Int,
    ): String
}
