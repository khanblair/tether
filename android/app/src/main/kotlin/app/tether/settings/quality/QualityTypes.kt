package app.tether.settings.quality

/** Why a quality settings call failed. Each value has one sentence in [QualityText]. */
enum class QualityFailure {
    /** The project does not exist in the core. */
    NotFound,

    /** The core could not read or write the settings. */
    Unavailable,

    /** This build has no core call that saves a project's quality limits. */
    SaveUnsupported,

    /** Any other failure. */
    Unknown,
}

/** A failed gateway call. The ViewModel reads [failure] and shows its sentence. */
class QualityCallFailed(
    val failure: QualityFailure,
) : Exception(failure.name)

/** One built-in rule as the core lists it. [family] is `smell` or `slop`. */
data class QualityRuleInfo(
    val id: String,
    val family: String,
)

/**
 * The effective quality settings for one project. [thresholds] holds the numeric limits by their
 * core key, such as `function_lines`. [disabledRules] holds the rule ids that are off.
 */
data class QualitySettings(
    val thresholds: Map<String, Int>,
    val disabledRules: Set<String>,
)

/** The two rule families on the screen. */
enum class QualityFamily {
    Smell,
    Slop,
    ;

    companion object {
        /** The family for a core family string, or null when the core sends an unknown one. */
        fun of(family: String): QualityFamily? =
            when (family) {
                "smell" -> Smell
                "slop" -> Slop
                else -> null
            }
    }
}

/**
 * One rule row. [threshold] is null for a rule that has only an on or off state. [limit] is the
 * effective limit, or null when [threshold] is null.
 */
data class QualityRow(
    val ruleId: String,
    val family: QualityFamily,
    val enabled: Boolean,
    val threshold: ThresholdSpec?,
    val limit: Int?,
)

/** The loaded screen content: the rows of each family, in the core's order. */
data class QualityContent(
    val smell: List<QualityRow>,
    val slop: List<QualityRow>,
) {
    /** The row for [ruleId], or null when the core did not list it. */
    fun rowFor(ruleId: String): QualityRow? = (smell + slop).firstOrNull { it.ruleId == ruleId }

    /** The number of rules in [family] that are on. */
    fun onCount(family: QualityFamily): Int = rowsOf(family).count { it.enabled }

    /** The rows of [family]. */
    fun rowsOf(family: QualityFamily): List<QualityRow> =
        when (family) {
            QualityFamily.Smell -> smell
            QualityFamily.Slop -> slop
        }
}
