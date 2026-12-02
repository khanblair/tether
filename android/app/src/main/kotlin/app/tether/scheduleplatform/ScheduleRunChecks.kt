package app.tether.scheduleplatform

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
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
        val provider =
            ProviderView.entries.firstOrNull { it.name == draft.provider }
                ?: return "Provider is unavailable"
        return when {
            module.projectGateway.load(draft.projectId) == null -> "Project is unavailable"
            !module.providerGateway.hasKey(provider) -> "Provider key is unavailable"
            module.sessionSettings
                .models(provider)
                .none { it.id == draft.modelId && it.tools != false } ->
                "Model cannot run this task"
            else -> null
        }
    }

    private fun capabilityFailure(draft: ScheduleDraftView): String? {
        val capability = requiredCapability(module.scheduleGateway.runtime, draft.templateId)
        return when {
            capability.contains("GitHub") &&
                !runCatching { module.githubGateway.status().signedIn }.getOrDefault(false) ->
                "GitHub connection is unavailable"
            capability.contains("CI") &&
                runCatching { module.executorsGateway.ciReadiness(draft.projectId) }.getOrNull() !=
                CiReadiness.Ready ->
                "CI is unavailable for this project"
            else -> null
        }
    }

    private fun networkFailure(draft: ScheduleDraftView): String? =
        if (draft.requiresNetwork && !networkAvailable()) "Network is unavailable" else null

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
 * The prompt the session gets. The weekly cost template adds the project's recorded usage, and
 * every prompt ends with the rule about sources.
 */
internal fun groundedPrompt(
    draft: ScheduleDraftView,
    databasePath: String,
): String {
    val instruction =
        "Use only available local or connected sources. Link source files, issues, " +
            "pull requests, or runs when available. Say when a source is unavailable; " +
            "do not invent results."
    if (draft.templateId != TEMPLATE_WEEKLY_COST) return "${draft.prompt}\n\n$instruction"
    val offsetMinutes =
        java.util.TimeZone
            .getDefault()
            .getOffset(System.currentTimeMillis()) / MILLIS_PER_MINUTE
    val usage =
        UsageRuntime(databasePath)
            .usageSummary(USAGE_DAYS, offsetMinutes)
            .byProject
            .firstOrNull { it.projectId == draft.projectId }
    val facts =
        if (usage == null) {
            "No recorded usage for this project in the last seven display days."
        } else {
            "Recorded local usage for this project in the last seven display days: " +
                "input tokens ${usage.tokensIn}, output tokens ${usage.tokensOut}, " +
                "cost ${usage.costMicros} USD micros."
        }
    return "${draft.prompt}\n\n$facts\n\n$instruction"
}
