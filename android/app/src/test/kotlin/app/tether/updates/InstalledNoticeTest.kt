package app.tether.updates

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InstalledNoticeTest {
    private val now = 10_000_000L

    @Test
    fun anInstallHandedOverJustNowIsRecent() {
        assertTrue(installIsRecent(markedAt = now - 5_000L, now = now))
        assertTrue(installIsRecent(markedAt = now - INSTALL_WINDOW_MS, now = now))
    }

    @Test
    fun anOldMarkIsNotRecent() {
        assertFalse(installIsRecent(markedAt = now - INSTALL_WINDOW_MS - 1L, now = now))
    }

    @Test
    fun noMarkAndAMarkFromTheFutureAreNotRecent() {
        assertFalse(installIsRecent(markedAt = null, now = now))
        assertFalse(installIsRecent(markedAt = now + 1L, now = now))
    }

    @Test
    fun theUpdateChannelIsInTheChannelList() {
        assertTrue(
            app.tether.settings.TETHER_CHANNELS
                .any { it.id == UPDATE_CHANNEL_ID },
        )
    }
}
