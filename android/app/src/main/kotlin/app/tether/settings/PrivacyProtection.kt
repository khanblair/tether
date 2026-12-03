package app.tether.settings

/** Whether the activity should set Android's secure-window flag. */
internal fun shouldUseSecureWindow(hideInScreenshots: Boolean): Boolean = hideInScreenshots
