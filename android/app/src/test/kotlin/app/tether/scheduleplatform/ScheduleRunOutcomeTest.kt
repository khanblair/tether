package app.tether.scheduleplatform

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.SessionStatusView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleRunOutcomeTest {
    @Test
    fun a_turn_ends_only_after_it_was_seen_active() {
        assertFalse(turnEnded(observedActive = false, status = SessionStatusView.IDLE))
        assertTrue(turnEnded(observedActive = true, status = SessionStatusView.IDLE))
    }

    @Test
    fun a_streaming_session_does_not_end_a_turn() {
        assertFalse(turnEnded(observedActive = true, status = SessionStatusView.STREAMING))
    }

    @Test
    fun idle_session_update_does_not_end_the_run() {
        assertFalse(sessionEndsRun(SessionStatusView.IDLE))
        assertFalse(sessionEndsRun(SessionStatusView.STREAMING))
    }

    @Test
    fun approval_pause_failure_and_interrupt_end_the_run() {
        assertTrue(sessionEndsRun(SessionStatusView.AWAITING_APPROVAL))
        assertTrue(sessionEndsRun(SessionStatusView.PAUSED))
        assertTrue(sessionEndsRun(SessionStatusView.FAILED))
        assertTrue(sessionEndsRun(SessionStatusView.INTERRUPTED))
    }

    @Test
    fun session_status_maps_to_the_durable_run_status() {
        assertEquals("waiting_approval", SessionStatusView.AWAITING_APPROVAL.toRunStatus())
        assertEquals("blocked", SessionStatusView.PAUSED.toRunStatus())
        assertEquals("failed", SessionStatusView.FAILED.toRunStatus())
        assertEquals("stopped", SessionStatusView.INTERRUPTED.toRunStatus())
        assertEquals("completed", SessionStatusView.IDLE.toRunStatus())
        assertEquals("failed", SessionStatusView.STREAMING.toRunStatus())
    }

    @Test
    fun schedule_permission_modes_map_to_core_modes() {
        assertEquals(PermissionModeView.PLAN, "plan".toCoreMode())
        assertEquals(PermissionModeView.ACCEPT_EDITS, "accept_edits".toCoreMode())
        assertEquals(PermissionModeView.ASK, "ask".toCoreMode())
        assertEquals(PermissionModeView.ASK, "unknown".toCoreMode())
    }

    @Test
    fun a_bypass_run_never_ends_on_an_approval_pause() {
        assertFalse(sessionEndsRun(SessionStatusView.AWAITING_APPROVAL, refusesApprovals = true))
        assertFalse(
            turnEnded(
                observedActive = true,
                status = SessionStatusView.AWAITING_APPROVAL,
                refusesApprovals = true,
            ),
        )
    }

    @Test
    fun a_bypass_run_still_ends_on_every_other_terminal_status() {
        assertTrue(sessionEndsRun(SessionStatusView.PAUSED, refusesApprovals = true))
        assertTrue(sessionEndsRun(SessionStatusView.FAILED, refusesApprovals = true))
        assertTrue(sessionEndsRun(SessionStatusView.INTERRUPTED, refusesApprovals = true))
        assertTrue(
            turnEnded(
                observedActive = true,
                status = SessionStatusView.IDLE,
                refusesApprovals = true,
            ),
        )
    }

    @Test
    fun bypass_is_never_saved_on_the_session_but_turned_on_in_the_open_one() {
        assertEquals(PermissionModeView.ASK, "bypass".toCoreMode())
        assertTrue("bypass".runsInBypass())
        assertFalse("ask".runsInBypass())
        assertFalse("plan".runsInBypass())
        assertFalse("accept_edits".runsInBypass())
    }

    @Test
    fun a_bypass_poll_refuses_the_waiting_calls_and_keeps_going_until_the_turn_ends() {
        val poll = RunPoll(refusesApprovals = true)
        var refused = 0

        assertNull(poll.next(SessionStatusView.STREAMING) { 0 })
        assertNull(poll.next(SessionStatusView.AWAITING_APPROVAL) { ++refused })
        assertNull(poll.next(SessionStatusView.STREAMING) { 0 })

        assertEquals(1, refused)
        assertEquals(SessionStatusView.IDLE, poll.next(SessionStatusView.IDLE) { 0 })
    }

    @Test
    fun a_bypass_poll_that_can_refuse_nothing_ends_as_waiting_after_the_limit() {
        val poll = RunPoll(refusesApprovals = true)
        poll.next(SessionStatusView.STREAMING) { 0 }

        repeat(MAX_UNANSWERED_POLLS - 1) {
            assertNull(poll.next(SessionStatusView.AWAITING_APPROVAL) { 0 })
        }

        assertEquals(
            SessionStatusView.AWAITING_APPROVAL,
            poll.next(SessionStatusView.AWAITING_APPROVAL) { 0 },
        )
    }

    @Test
    fun a_poll_for_a_task_that_may_ask_ends_on_an_approval_pause_and_never_refuses() {
        val poll = RunPoll(refusesApprovals = false)
        var refused = 0
        poll.next(SessionStatusView.STREAMING) { 0 }

        val ended = poll.next(SessionStatusView.AWAITING_APPROVAL) { ++refused }

        assertEquals(SessionStatusView.AWAITING_APPROVAL, ended)
        assertEquals(0, refused)
    }

    @Test
    fun a_failed_turn_note_is_the_core_message_without_spaces_around_it() {
        assertEquals(
            "The provider rejected the request: model unavailable",
            failureNote("  The provider rejected the request: model unavailable\n"),
        )
    }

    @Test
    fun a_failed_turn_without_a_message_has_no_note() {
        assertNull(failureNote(null))
        assertNull(failureNote("   "))
    }

    @Test
    fun a_long_failure_note_is_cut_to_the_limit() {
        assertEquals(MAX_FAILURE_NOTE, failureNote("x".repeat(MAX_FAILURE_NOTE * 3))?.length)
    }
}
