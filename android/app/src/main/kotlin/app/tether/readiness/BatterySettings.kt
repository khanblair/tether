package app.tether.readiness

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings

/** One candidate system screen. The package is optional for an explicit OEM screen. */
data class BatteryIntentCandidate(
    val action: String,
    val packageName: String? = null,
    val data: String? = null,
)

/** The fallback order is part of the product behavior and is kept pure for tests. */
fun batteryIntentCandidates(
    guide: OemBatteryGuide,
    packageName: String,
): List<BatteryIntentCandidate> {
    val oem =
        when (guide.kind) {
            OemBatteryKind.Xiaomi ->
                BatteryIntentCandidate(
                    "miui.intent.action.APP_PERM_EDITOR",
                    guide.autostartPackages.firstOrNull(),
                )
            OemBatteryKind.Huawei ->
                BatteryIntentCandidate(
                    "huawei.intent.action.HSM_BOOTAPP_MANAGER",
                    guide.autostartPackages.firstOrNull(),
                )
            OemBatteryKind.Oppo ->
                BatteryIntentCandidate(
                    "com.coloros.safecenter.action.STARTUP_MANAGER",
                    guide.autostartPackages.firstOrNull(),
                )
            OemBatteryKind.Vivo ->
                BatteryIntentCandidate(
                    "com.iqoo.secure.ui.phoneoptimize.BgStartUpManager",
                    guide.autostartPackages.firstOrNull(),
                )
            OemBatteryKind.Samsung,
            OemBatteryKind.Transsion,
            OemBatteryKind.Generic,
            -> null
        }
    return buildList {
        oem?.let(::add)
        add(
            BatteryIntentCandidate(
                Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                data = "package:$packageName",
            ),
        )
        add(BatteryIntentCandidate(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
        add(
            BatteryIntentCandidate(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                data = "package:$packageName",
            ),
        )
    }
}

/** The system calls used by the battery screen. They take plain candidates, not Intents. */
interface BatteryIntentResolver {
    /** True when the system has an activity for [candidate]. */
    fun canResolve(candidate: BatteryIntentCandidate): Boolean

    /** Starts [candidate]. */
    fun start(candidate: BatteryIntentCandidate)
}

/** Opens the first available OEM or Android battery screen. */
class BatterySettingsLauncher(
    private val resolver: BatteryIntentResolver,
) {
    fun open(
        guide: OemBatteryGuide,
        packageName: String,
    ): Boolean =
        batteryIntentCandidates(guide, packageName).any { candidate ->
            resolver.canResolve(candidate) && runCatching { resolver.start(candidate) }.isSuccess
        }
}

/** Builds the system Intent for this candidate screen. */
fun BatteryIntentCandidate.toIntent(): Intent {
    val candidate = this
    return Intent(candidate.action).apply {
        candidate.packageName?.let(::setPackage)
        candidate.data?.let { value -> setData(Uri.parse(value)) }
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
}

/** Reads the exemption state shown by the screen. */
class AndroidBatteryStateSource(
    private val context: Context,
) {
    fun isExempt(): Boolean =
        context.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(
            context.packageName,
        ) == true
}

/** Accessible label for the exemption state. */
enum class BatteryStateLabel {
    Exempt,
    NeedsAction,
}

fun batteryStateLabel(exempt: Boolean): BatteryStateLabel =
    if (exempt) BatteryStateLabel.Exempt else BatteryStateLabel.NeedsAction
