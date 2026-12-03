package app.tether.readiness

/** The device families with a known background-run setting. */
enum class OemBatteryKind {
    Xiaomi,
    Huawei,
    Oppo,
    Vivo,
    Samsung,
    Transsion,
    Generic,
}

/** Pure OEM guidance data. UI text stays in resources. */
data class OemBatteryGuide(
    val kind: OemBatteryKind,
    val autostartPackages: List<String>,
)

private val oemGuideRules =
    listOf(
        setOf("xiaomi", "redmi", "poco") to
            OemBatteryGuide(OemBatteryKind.Xiaomi, listOf("com.miui.securitycenter")),
        setOf("huawei", "honor") to
            OemBatteryGuide(OemBatteryKind.Huawei, listOf("com.huawei.systemmanager")),
        setOf("oppo", "realme", "oneplus") to
            OemBatteryGuide(OemBatteryKind.Oppo, listOf("com.coloros.safecenter")),
        setOf("vivo", "iqoo") to
            OemBatteryGuide(OemBatteryKind.Vivo, listOf("com.iqoo.secure")),
        setOf("samsung") to OemBatteryGuide(OemBatteryKind.Samsung, emptyList()),
        setOf("tecno", "infinix", "itel", "transsion") to
            OemBatteryGuide(OemBatteryKind.Transsion, emptyList()),
    )

/** Chooses guidance from the manufacturer first, then the brand. */
fun oemBatteryGuide(
    manufacturer: String,
    brand: String,
): OemBatteryGuide {
    val values = "$manufacturer $brand".lowercase()
    val matchingGuide =
        oemGuideRules
            .firstOrNull { (keywords, _) ->
                keywords.any { keyword -> values.contains(keyword) }
            }?.second
    return matchingGuide ?: OemBatteryGuide(OemBatteryKind.Generic, emptyList())
}

/** Whether the first long-run guidance offer should be shown. */
fun shouldOfferBatteryGuidance(
    completedLongRun: Boolean,
    alreadyShown: Boolean,
    exempt: Boolean,
): Boolean = completedLongRun && !alreadyShown && !exempt
