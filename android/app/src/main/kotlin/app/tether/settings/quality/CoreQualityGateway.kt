package app.tether.settings.quality

import app.tether.core.generated.QualityRuntime
import app.tether.core.generated.QualityRuntimeException

/**
 * The real gateway over the UniFFI [QualityRuntime]. It reads the rules and the effective settings.
 *
 * The core has no call that saves or resets a project's `[quality]` limit yet. [saveThreshold]
 * and [resetThreshold] therefore fail with [QualityFailure.SaveUnsupported] until the core adds
 * that setter. See the report that added this file for the signature needed.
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
            )
        }

    @Suppress("UnusedParameter")
    override fun saveThreshold(
        projectId: String,
        key: String,
        value: Int,
    ): Unit = throw QualityCallFailed(QualityFailure.SaveUnsupported)

    @Suppress("UnusedParameter")
    override fun resetThreshold(
        projectId: String,
        key: String,
    ): Unit = throw QualityCallFailed(QualityFailure.SaveUnsupported)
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
    }
