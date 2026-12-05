package app.tether.scheduleplatform

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.SessionStatusView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
}
