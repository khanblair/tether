package app.tether.settings.quality

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class QualityRowsTest {
    private val rules = FakeQualityGateway().builtInRules()

    @Test
    fun the_gate_is_on_unless_the_core_says_it_is_off() {
        val on = QualitySettings(thresholds = emptyMap(), disabledRules = emptySet())
        val off = on.copy(gateEnabled = false)

        assertTrue(buildQualityContent(rules, on).gateEnabled)
        assertFalse(buildQualityContent(rules, off).gateEnabled)
    }
}
