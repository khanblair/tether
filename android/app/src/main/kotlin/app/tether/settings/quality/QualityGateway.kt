package app.tether.settings.quality

/**
 * Quality settings calls. Every call blocks, so callers run it off the main thread. A failed call
 * throws [QualityCallFailed].
 */
interface QualityGateway {
    /** The built-in rules, in the order the core lists them. */
    fun builtInRules(): List<QualityRuleInfo>

    /** The effective thresholds and disabled rules for [projectId]. */
    fun settings(projectId: String): QualitySettings

    /** Saves [value] as the project's own limit for the threshold [key]. */
    fun saveThreshold(
        projectId: String,
        key: String,
        value: Int,
    )

    /** Removes the project's own limit for the threshold [key], so the default applies again. */
    fun resetThreshold(
        projectId: String,
        key: String,
    )
}
