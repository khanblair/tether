package app.tether.scheduleplatform

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import app.tether.core.generated.ProjectUsageView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.ScheduleDraftView
import app.tether.core.generated.UsageRuntime
import app.tether.di.AppModule
import app.tether.settings.executors.CiReadiness

private const val MILLIS_PER_MINUTE = 60_000
private const val USAGE_DAYS = 7u
private const val TEMPLATE_WEEKLY_COST = "weekly-cost-and-usage"

/** Checks that must pass before a due task starts a session. The first failure is the reason. */
internal class ScheduleRunChecks(
    private val context: Context,
    private val module: AppModule,
) {
    fun failure(draft: ScheduleDraftView): String? =
        providerFailure(draft) ?: capabilityFailure(draft) ?: networkFailure(draft)

    private fun providerFailure(draft: ScheduleDraftView): String? {
        val provider = ProviderView.entries.firstOrNull { it.name == draft.provider }
        return providerBlockReason(
            providerKnown = provider != null,
            projectFound = {
                draft.projectId.isBlank() || module.projectGateway.load(draft.projectId) != null
            },
            hasKey = { provider != null && module.providerGateway.hasKey(provider) },
            modelRunnable = {
                provider != null &&
                    module.sessionSettings.models(provider).any {
                        it.id == draft.modelId && it.tools != false
                    }
            },
        )
    }

    private fun capabilityFailure(draft: ScheduleDraftView): String? {
        val capability = requiredCapability(module.scheduleGateway.runtime, draft.templateId)
        return capabilityBlockReason(
            capability = capability,
            githubSignedIn = {
                runCatching { module.githubGateway.status().signedIn }.getOrDefault(false)
            },
            ciReady = {
                runCatching { module.executorsGateway.ciReadiness(draft.projectId) }
                    .getOrNull() == CiReadiness.Ready
            },
        )
    }

    private fun networkFailure(draft: ScheduleDraftView): String? =
        networkBlockReason(draft.requiresNetwork) { networkAvailable() }

    private fun networkAvailable(): Boolean {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val network = manager?.activeNetwork
        val capabilities =
            if (manager != null && network != null) {
                manager.getNetworkCapabilities(network)
            } else {
                null
            }
        return capabilities?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
    }
}

/**
 * The first failed check, or null when the task may run. A check is read only when the checks
 * before it pass. A missing charging check is not part of this list: scheduled runs may use
 * battery power.
 */
internal fun providerBlockReason(
    providerKnown: Boolean,
    projectFound: () -> Boolean,
    hasKey: () -> Boolean,
    modelRunnable: () -> Boolean,
): String? =
    when {
        !providerKnown -> "Provider is unavailable"
        !projectFound() -> "Project is unavailable"
        !hasKey() -> "Provider key is unavailable"
        !modelRunnable() -> "Model cannot run this task"
        else -> null
    }

/** The reason a template's GitHub or CI capability blocks the run, or null when it does not. */
internal fun capabilityBlockReason(
    capability: String,
    githubSignedIn: () -> Boolean,
    ciReady: () -> Boolean,
): String? =
    when {
        capability.contains("GitHub") && !githubSignedIn() -> "GitHub connection is unavailable"
        capability.contains("CI") && !ciReady() -> "CI is unavailable for this project"
        else -> null
    }

/** The reason a run that needs the network is blocked, or null when it may run. */
internal fun networkBlockReason(
    requiresNetwork: Boolean,
    networkAvailable: () -> Boolean,
): String? = if (requiresNetwork && !networkAvailable()) "Network is unavailable" else null

/** The rule about sources that every scheduled prompt ends with. */
internal const val SOURCE_INSTRUCTION =
    "Use only available local or connected sources. Link source files, issues, " +
        "pull requests, or runs when available. Say when a source is unavailable; " +
        "do not invent results."

/**
 * The prompt text. [usageFacts] is set only for the weekly cost template. Every prompt ends with
 * the source rule.
 */
internal fun groundedPromptText(
    prompt: String,
    usageFacts: String?,
): String =
    if (usageFacts == null) {
        "$prompt\n\n$SOURCE_INSTRUCTION"
    } else {
        "$prompt\n\n$usageFacts\n\n$SOURCE_INSTRUCTION"
    }

/** The recorded-usage sentence for the weekly cost template. Null usage means none was recorded. */
internal fun usageFactsText(usage: ProjectUsageView?): String =
    if (usage == null) {
        "No recorded usage for this project in the last seven display days."
    } else {
        "Recorded local usage for this project in the last seven display days: " +
            "input tokens ${usage.tokensIn}, output tokens ${usage.tokensOut}, " +
            "cost ${usage.costMicros} USD micros."
    }

/**
 * The prompt the session gets. The weekly cost template adds the project's recorded usage, and
 * every prompt ends with the rule about sources.
 */
internal fun groundedPrompt(
    draft: ScheduleDraftView,
    databasePath: String,
): String {
    if (draft.templateId != TEMPLATE_WEEKLY_COST) return groundedPromptText(draft.prompt, null)
    val offsetMinutes =
        java.util.TimeZone
            .getDefault()
            .getOffset(System.currentTimeMillis()) / MILLIS_PER_MINUTE
    val usage =
        UsageRuntime(databasePath)
            .usageSummary(USAGE_DAYS, offsetMinutes)
            .byProject
            .firstOrNull { it.projectId == draft.projectId }
    return groundedPromptText(draft.prompt, usageFactsText(usage))
}
