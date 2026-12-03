package app.tether.settings

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PrivacyProtectionTest {
    @Test
    fun a_hidden_screen_uses_the_secure_window_flag() {
        assertTrue(shouldUseSecureWindow(true))
    }

    @Test
    fun a_visible_screen_clears_the_secure_window_flag() {
        assertFalse(shouldUseSecureWindow(false))
    }
}
