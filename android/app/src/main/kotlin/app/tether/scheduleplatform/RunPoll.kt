package app.tether.scheduleplatform

import app.tether.core.generated.SessionStatusView

/** Polls with nothing to refuse before a stuck run ends as waiting for approval (5 s). */
internal const val MAX_UNANSWERED_POLLS = 10

/**
 * Reads one session status per poll and says when the run is over. A run that [refusesApprovals]
 * (Bypass) never stops for an approval: each poll that finds the session waiting asks the caller
 * to refuse the waiting calls, and only a session where nothing can be refused ends the run.
 */
internal class RunPoll(
    private val refusesApprovals: Boolean,
) {
    private var observedActive = false
    private var unanswered = 0

    /**
     * The status that ends the run, or null while the turn goes on. [refuse] denies every call
     * waiting for approval and returns how many it denied.
     */
    fun next(
        status: SessionStatusView,
        refuse: () -> Int,
    ): SessionStatusView? {
        if (refusesApprovals && status == SessionStatusView.AWAITING_APPROVAL) {
            unanswered = if (refuse() > 0) 0 else unanswered + 1
            if (unanswered >= MAX_UNANSWERED_POLLS) return status
        }
        if (status !in terminalStatuses(refusesApprovals)) observedActive = true
        return status.takeIf { turnEnded(observedActive, status, refusesApprovals) }
    }
}
