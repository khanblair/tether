package app.tether.session.tools

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RunFooterTest {
    private val header =
        "executor: sandbox\nreason: task\nexit code 2\nduration: 2004 ms\nout"

    @Test
    fun a_saved_run_header_gives_exit_code_and_duration() {
        assertEquals(RunFooter(exitCode = 2, durationMs = 2004L), parseRunFooter(header))
    }

    @Test
    fun a_timed_out_run_has_no_exit_code() {
        val output = "executor: linux\nreason: task\ntimed out after 30s\nduration: 30000 ms\n"

        assertEquals(RunFooter(exitCode = null, durationMs = 30000L), parseRunFooter(output))
    }

    @Test
    fun live_output_without_a_header_gives_no_footer() {
        assertNull(parseRunFooter("hello\nexit code 2\n"))
    }

    @Test
    fun elapsed_under_a_minute_shows_seconds_with_one_decimal() {
        assertEquals(Elapsed(minutes = 0, seconds = 1, tenths = 2), elapsedOf(1234))
        assertEquals(Elapsed(minutes = 0, seconds = 0, tenths = 0), elapsedOf(40))
    }

    @Test
    fun elapsed_from_a_minute_splits_minutes_and_seconds() {
        assertEquals(Elapsed(minutes = 2, seconds = 4, tenths = 0), elapsedOf(124_000))
    }
}
