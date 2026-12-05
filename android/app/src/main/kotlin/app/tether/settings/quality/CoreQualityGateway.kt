package app.tether.settings.quality

import app.tether.core.generated.QualityRuntime
import app.tether.core.generated.QualityRuntimeException

/**
 * The real gateway over the UniFFI [QualityRuntime]. It reads the rules and the effective
 * settings, and saves or clears one project limit through `setProjectThreshold`.
 */
class CoreQualityGateway(
    private val runtime: Lazy<QualityRuntime>,
) : QualityGateway {
    override fun builtInRules(): List<QualityRuleInfo> =
        guardQuality {
            runtime.value.listQualityRules().map { rule ->
                QualityRuleInfo(id = rule.id, family = rule.family)
            }
        }

    override fun settings(projectId: String): QualitySettings =
        guardQuality {
            val view = runtime.value.effectiveQuality(projectId)
            QualitySettings(
                thresholds =
                    view.thresholds
                        .mapNotNull { threshold ->
                            threshold.value.toIntOrNull()?.let { threshold.key to it }
                        }.toMap(),
                disabledRules = view.disabledRules.toSet(),
                gateEnabled = view.enabled,
            )
        }

    override fun saveThreshold(
        projectId: String,
        key: String,
        value: Int,
    ) {
        if (value < 0) throw QualityCallFailed(QualityFailure.InvalidValue)
        guardQuality { runtime.value.setProjectThreshold(projectId, key, value.toUInt()) }
    }

    override fun resetThreshold(
        projectId: String,
        key: String,
    ) {
        guardQuality { runtime.value.setProjectThreshold(projectId, key, null) }
    }
}

/**
 * Maps the core's errors to [QualityCallFailed]. The core's error text can hold detail, so only
 * the failure kind is kept. Other errors pass through to the caller.
 */
@Suppress("SwallowedException")
private inline fun <T> guardQuality(block: () -> T): T =
    try {
        block()
    } catch (_: QualityRuntimeException.NotFound) {
        throw QualityCallFailed(QualityFailure.NotFound)
    } catch (_: QualityRuntimeException.Unavailable) {
        throw QualityCallFailed(QualityFailure.Unavailable)
    } catch (_: QualityRuntimeException.InvalidValue) {
        throw QualityCallFailed(QualityFailure.InvalidValue)
    }
