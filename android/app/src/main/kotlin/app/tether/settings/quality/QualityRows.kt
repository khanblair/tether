package app.tether.settings.quality

/**
 * Builds the screen rows from the core's rule list and the project's effective settings. A rule
 * with a family the app does not know is left out. The core's order is kept.
 */
fun buildQualityContent(
    rules: List<QualityRuleInfo>,
    settings: QualitySettings,
): QualityContent {
    val rows =
        rules.mapNotNull { rule ->
            val family = QualityFamily.of(rule.family) ?: return@mapNotNull null
            val threshold = QualityCatalog.textFor(rule.id)?.threshold
            QualityRow(
                ruleId = rule.id,
                family = family,
                enabled = rule.id !in settings.disabledRules,
                threshold = threshold,
                limit = threshold?.let { settings.thresholds[it.key] ?: it.defaultLimit },
            )
        }
    return QualityContent(
        smell = rows.filter { it.family == QualityFamily.Smell },
        slop = rows.filter { it.family == QualityFamily.Slop },
        gateEnabled = settings.gateEnabled,
    )
}
