package app.tether.session.tools

import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus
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
    fun typed_footer_wins_over_text() {
        val call =
            ToolCallUi(
                id = "run-1",
                tool = "run",
                target = "task",
                status = ToolStatus.Succeeded,
                output = header,
                outputTruncated = false,
                exitCode = 7,
                durationMs = 9L,
            )

        assertEquals(RunFooter(exitCode = 7, durationMs = 9L), call.runFooter())
    }

    @Test
    fun absent_typed_footer_falls_back_to_text() {
        val call = ToolCallUi("run-1", "run", "task", ToolStatus.Succeeded, header, false)

        assertEquals(RunFooter(exitCode = 2, durationMs = 2004L), call.runFooter())
    }

    @Test
    fun absent_typed_footer_and_text_give_no_footer() {
        val call = ToolCallUi("run-1", "run", "task", ToolStatus.Succeeded, "output", false)

        assertNull(call.runFooter())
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

    @Test
    fun the_header_lines_the_card_shows_are_stripped_from_the_output() {
        val output =
            "executor: linux\nreason: executor selected\nexit code 0\n" +
                "duration: 1612 ms\nmain.js status 200"
        assertEquals("main.js status 200", stripRunHeader(output))
    }

    @Test
    fun a_header_with_no_output_strips_to_nothing() {
        val output = "executor: linux\nreason: executor selected\nexit code 0\nduration: 5 ms\n"
        assertEquals("", stripRunHeader(output))
    }

    @Test
    fun a_timeout_line_stays_because_the_footer_does_not_show_it() {
        val output =
            "executor: linux\nreason: executor selected\ntimed out after 30 s\n" +
                "duration: 30000 ms\npartial"
        assertEquals("timed out after 30 s\npartial", stripRunHeader(output))
    }

    @Test
    fun output_with_no_header_is_left_as_it_is() {
        assertEquals("line one\nline two", stripRunHeader("line one\nline two"))
    }
}
