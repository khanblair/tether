package app.tether.settings.quality

/**
 * A scripted [QualityGateway]. It records each save and reset, and fails a call when the matching
 * failure is set. A reset removes the key, so the default applies again, as the core does.
 */
class FakeQualityGateway(
    var rules: List<QualityRuleInfo> = sampleRules(),
    var current: QualitySettings =
        QualitySettings(thresholds = mapOf("function_lines" to 50), disabledRules = emptySet()),
) : QualityGateway {
    var loadFailure: QualityFailure? = null
    var writeFailure: QualityFailure? = null
    val saves = mutableListOf<Triple<String, String, Int>>()
    val resets = mutableListOf<Pair<String, String>>()

    override fun builtInRules(): List<QualityRuleInfo> = rules

    override fun settings(projectId: String): QualitySettings {
        loadFailure?.let { throw QualityCallFailed(it) }
        return current
    }

    override fun saveThreshold(
        projectId: String,
        key: String,
        value: Int,
    ) {
        writeFailure?.let { throw QualityCallFailed(it) }
        saves += Triple(projectId, key, value)
        current = current.copy(thresholds = current.thresholds + (key to value))
    }

    override fun resetThreshold(
        projectId: String,
        key: String,
    ) {
        writeFailure?.let { throw QualityCallFailed(it) }
        resets += projectId to key
        current = current.copy(thresholds = current.thresholds - key)
    }

    companion object {
        fun sampleRules(): List<QualityRuleInfo> =
            listOf(
                QualityRuleInfo("smell.function_length", "smell"),
                QualityRuleInfo("smell.magic_number", "smell"),
                QualityRuleInfo("slop.generic_name", "slop"),
            )
    }
}
