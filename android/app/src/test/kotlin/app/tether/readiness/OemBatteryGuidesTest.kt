package app.tether.readiness

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OemBatteryGuidesTest {
    @Test
    fun mapsEveryNamedOemAndUnknown() {
        assertEquals(OemBatteryKind.Xiaomi, oemBatteryGuide("Xiaomi", "Redmi").kind)
        assertEquals(OemBatteryKind.Huawei, oemBatteryGuide("Huawei", "Honor").kind)
        assertEquals(OemBatteryKind.Oppo, oemBatteryGuide("Oppo", "OnePlus").kind)
        assertEquals(OemBatteryKind.Vivo, oemBatteryGuide("Vivo", "iQOO").kind)
        assertEquals(OemBatteryKind.Samsung, oemBatteryGuide("Samsung", "").kind)
        assertEquals(OemBatteryKind.Transsion, oemBatteryGuide("Tecno", "").kind)
        assertEquals(OemBatteryKind.Transsion, oemBatteryGuide("Infinix", "").kind)
        assertEquals(OemBatteryKind.Transsion, oemBatteryGuide("itel", "").kind)
        assertEquals(OemBatteryKind.Generic, oemBatteryGuide("Google", "Pixel").kind)
    }

    @Test
    fun launcherCandidatesEndWithSafeAndroidFallbacks() {
        val candidates =
            batteryIntentCandidates(
                oemBatteryGuide("Xiaomi", "Poco"),
                "app.tether",
            )

        assertEquals(
            listOf(
                "miui.intent.action.APP_PERM_EDITOR",
                "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS",
                "android.settings.APPLICATION_DETAILS_SETTINGS",
            ),
            candidates.map { it.action },
        )
        assertEquals("package:app.tether", candidates[2].data)
    }

    @Test
    fun launcherStartsFirstResolvableCandidate() {
        val started = mutableListOf<String>()
        val resolver =
            object : BatteryIntentResolver {
                override fun canResolve(candidate: BatteryIntentCandidate): Boolean =
                    candidate.action == "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS"

                override fun start(candidate: BatteryIntentCandidate) {
                    started += candidate.action
                }
            }

        assertTrue(
            BatterySettingsLauncher(resolver).open(oemBatteryGuide("Huawei", ""), "app.tether"),
        )
        assertEquals(listOf("android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS"), started)
    }

    @Test
    fun stateLabelAndOfferPredicateMatchCurrentState() {
        assertEquals(BatteryStateLabel.Exempt, batteryStateLabel(true))
        assertEquals(BatteryStateLabel.NeedsAction, batteryStateLabel(false))
        assertTrue(
            shouldOfferBatteryGuidance(
                completedLongRun = true,
                alreadyShown = false,
                exempt = false,
            ),
        )
        assertFalse(
            shouldOfferBatteryGuidance(
                completedLongRun = true,
                alreadyShown = true,
                exempt = false,
            ),
        )
        assertTrue(isLongRun(LONG_RUN_GUIDANCE_THRESHOLD_MS))
    }
}
