package app.tether

import android.content.Context
import android.content.Intent

/**
 * The class name of the activity alias that notices of this app open. The alias is not exported,
 * so only this app can start it. [MainActivity] is exported for the launcher and for shares, and
 * any app can send it extras, so a route in an intent counts only when it came through the alias.
 */
internal const val INTERNAL_OPEN_ALIAS = "app.tether.InternalOpen"

/** An intent that opens the app through the alias, for a notice built by this app. */
internal fun internalOpenIntent(context: Context): Intent =
    Intent().setClassName(context, INTERNAL_OPEN_ALIAS)

/** True when [className] is the alias, which means this app built the intent. */
internal fun isInternalOpen(className: String?): Boolean = className == INTERNAL_OPEN_ALIAS
