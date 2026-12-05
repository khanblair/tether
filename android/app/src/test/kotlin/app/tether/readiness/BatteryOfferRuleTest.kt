package app.tether.readiness

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BatteryOfferRuleTest {
    private val threshold = BATTERY_OFFER_RUN_MS

    @Test
    fun shortRunThresholdIsTwoMinutes() {
        assertEquals(120_000L, BATTERY_OFFER_RUN_MS)
    }

    @Test
    fun everyKnownMakerOffersAtTheFirstSend() {
        OemBatteryKind.entries
            .filter { it != OemBatteryKind.Generic }
            .forEach { kind ->
                assertTrue(kind.name, shouldShowBatteryOffer(kind, false, true, 0L))
            }
    }

    @Test
    fun genericOrUnknownMakerDoesNotOfferAtTheFirstSend() {
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Generic, false, true, 0L))
        assertFalse(shouldShowBatteryOffer(null, false, true, 0L))
    }

    @Test
    fun genericOrUnknownMakerWaitsForTheRunThreshold() {
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Generic, false, false, threshold - 1))
        assertTrue(shouldShowBatteryOffer(OemBatteryKind.Generic, false, false, threshold))
        assertFalse(shouldShowBatteryOffer(null, false, false, threshold - 1))
        assertTrue(shouldShowBatteryOffer(null, false, false, threshold))
    }

    @Test
    fun knownMakerAlsoOffersOnceTheRunReachesThreshold() {
        assertTrue(shouldShowBatteryOffer(OemBatteryKind.Xiaomi, false, false, threshold))
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Xiaomi, false, false, threshold - 1))
    }

    @Test
    fun idleAppWithNoRunningTurnDoesNotOffer() {
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Samsung, false, false, 0L))
        assertFalse(shouldShowBatteryOffer(null, false, false, 0L))
    }

    @Test
    fun offerNeverRepeatsOnceShownOpenedOrExempt() {
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Xiaomi, true, true, 0L))
        assertFalse(shouldShowBatteryOffer(OemBatteryKind.Generic, true, false, threshold * 10))
        assertFalse(shouldShowBatteryOffer(null, true, false, threshold * 10))
    }

    @Test
    fun runningTimeIsZeroWithoutARunOrAStartTime() {
        assertEquals(0L, runningForMs(running = false, startedAtMs = 10L, nowMs = 5_000L))
        assertEquals(0L, runningForMs(running = true, startedAtMs = 0L, nowMs = 5_000L))
        assertEquals(4_990L, runningForMs(running = true, startedAtMs = 10L, nowMs = 5_000L))
    }
}
