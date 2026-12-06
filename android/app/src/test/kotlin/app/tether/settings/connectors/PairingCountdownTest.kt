package app.tether.settings.connectors

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PairingCountdownTest {
    @Test
    fun a_full_window_shows_ten_minutes() {
        assertEquals("10:00", pairingCountdown(openUntilMs = 600_000L, nowMs = 0L))
    }

    @Test
    fun the_countdown_shows_minutes_and_two_digit_seconds() {
        assertEquals("9:41", pairingCountdown(openUntilMs = 581_000L, nowMs = 0L))
    }

    @Test
    fun a_single_digit_second_has_a_leading_zero() {
        assertEquals("1:05", pairingCountdown(openUntilMs = 65_000L, nowMs = 0L))
    }

    @Test
    fun under_a_minute_shows_zero_minutes() {
        assertEquals("0:59", pairingCountdown(openUntilMs = 59_000L, nowMs = 0L))
    }

    @Test
    fun a_part_second_left_rounds_up_so_the_count_ends_on_one_second() {
        assertEquals("0:01", pairingCountdown(openUntilMs = 1L, nowMs = 0L))
        assertEquals("0:01", pairingCountdown(openUntilMs = 999L, nowMs = 0L))
        assertEquals("0:01", pairingCountdown(openUntilMs = 1_000L, nowMs = 0L))
        assertEquals("0:02", pairingCountdown(openUntilMs = 1_001L, nowMs = 0L))
    }

    @Test
    fun the_countdown_is_null_when_the_window_has_closed() {
        assertNull(pairingCountdown(openUntilMs = 5_000L, nowMs = 5_000L))
    }

    @Test
    fun the_countdown_is_null_long_after_the_window_closed() {
        assertNull(pairingCountdown(openUntilMs = 5_000L, nowMs = 90_000L))
    }
}
