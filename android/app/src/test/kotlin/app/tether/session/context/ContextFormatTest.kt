package app.tether.session.context

import org.junit.Assert.assertEquals
import org.junit.Test

class ContextFormatTest {
    private val parts =
        listOf(
            ContextPart("Tool definitions", 10_000L),
            ContextPart("user", 30_000L),
        )

    @Test
    fun parts_total_adds_every_part() {
        val report =
            ContextReport(window = null, usedTokens = 40_000L, percent = null, parts = parts)
        assertEquals(40_000L, report.partsTotal)
    }

    @Test
    fun a_bar_shares_the_window_when_the_window_is_known() {
        assertEquals(0.05f, partFraction(10_000L, window = 200_000L, total = 40_000L), 0.0001f)
    }

    @Test
    fun a_bar_shares_the_total_when_the_window_is_unknown() {
        assertEquals(0.25f, partFraction(10_000L, window = null, total = 40_000L), 0.0001f)
    }

    @Test
    fun a_bar_is_clamped_between_zero_and_one() {
        assertEquals(1f, partFraction(500_000L, window = 200_000L, total = 500_000L), 0f)
        assertEquals(0f, partFraction(-5L, window = 200_000L, total = 500_000L), 0f)
    }

    @Test
    fun a_bar_is_empty_when_nothing_has_a_size() {
        assertEquals(0f, partFraction(10L, window = null, total = 0L), 0f)
    }
}
