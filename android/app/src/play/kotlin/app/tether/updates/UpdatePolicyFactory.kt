package app.tether.updates

private object PlayUpdatePolicy : UpdatePolicy {
    override val automaticChecks: Boolean = false
    override val manualChecks: Boolean = false
    override val showUpdateBanner: Boolean = false
    override val playStoreUpdates: Boolean = true
}

/** Creates the Google Play policy for the Play build. */
fun createUpdatePolicy(): UpdatePolicy = PlayUpdatePolicy
