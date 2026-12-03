package app.tether.updates

/** The update behavior selected by the distribution flavor. */
interface UpdatePolicy {
    /** Whether the app checks for a newer release without a user action. */
    val automaticChecks: Boolean

    /** Whether the app may request a release check from its screens. */
    val manualChecks: Boolean

    /** Whether a newer release may appear in Home and Needs attention. */
    val showUpdateBanner: Boolean

    /** Whether About should direct the user to Google Play. */
    val playStoreUpdates: Boolean
}

/** The GitHub Releases policy used by the full flavor. */
internal object FullUpdatePolicy : UpdatePolicy {
    override val automaticChecks: Boolean = true
    override val manualChecks: Boolean = true
    override val showUpdateBanner: Boolean = true
    override val playStoreUpdates: Boolean = false
}
