package app.tether.scheduleplatform

import app.tether.core.generated.SessionStatusView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ScheduleApprovalRecoveryTest {
    @Test
    fun finished_session_closes_the_waiting_run() {
        assertEquals("completed", approvalRunOutcome(SessionStatusView.IDLE))
        assertEquals("failed", approvalRunOutcome(SessionStatusView.FAILED))
        assertEquals("stopped", approvalRunOutcome(SessionStatusView.INTERRUPTED))
    }

    @Test
    fun session_still_waiting_keeps_the_run_open() {
        assertNull(approvalRunOutcome(SessionStatusView.AWAITING_APPROVAL))
        assertNull(approvalRunOutcome(SessionStatusView.STREAMING))
        assertNull(approvalRunOutcome(SessionStatusView.PAUSED))
    }
}
