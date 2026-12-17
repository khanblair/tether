package app.tether.scheduleplatform

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.SessionStatusView

/** The session statuses that stop a turn from running. Idle is one of them. */
internal val TERMINAL_STATUSES =
    setOf(
        SessionStatusView.IDLE,
        SessionStatusView.AWAITING_APPROVAL,
        SessionStatusView.PAUSED,
        SessionStatusView.FAILED,
        SessionStatusView.INTERRUPTED,
    )

/**
 * The statuses that end a turn. A run that [refusesApprovals] never waits for an approval, so
 * AwaitingApproval is not an end for it: the service refuses the call and the turn goes on.
 */
internal fun terminalStatuses(refusesApprovals: Boolean): Set<SessionStatusView> =
    if (refusesApprovals) {
        TERMINAL_STATUSES - SessionStatusView.AWAITING_APPROVAL
    } else {
        TERMINAL_STATUSES
    }

/** What the service does with a start or stop command. */
internal enum class RunCommand { Stop, Start, Ignore }

/**
 * Stop always stops. Run starts a task only when it is not already running, so a duplicate
 * trigger never starts a second copy of the same work.
 */
internal fun runCommand(
    action: String?,
    alreadyRunning: Boolean,
): RunCommand =
    when {
        action == ScheduleRunService.ACTION_STOP -> RunCommand.Stop
        action == ScheduleRunService.ACTION_RUN && !alreadyRunning -> RunCommand.Start
        else -> RunCommand.Ignore
    }

/** A run the store marked missed. It does no work; it only reports a failure. */
internal fun isMissedRun(status: String): Boolean = status == "missed"

/** True once a turn has been seen active and the session then reports a terminal status. */
internal fun turnEnded(
    observedActive: Boolean,
    status: SessionStatusView,
    refusesApprovals: Boolean = false,
): Boolean = observedActive && status in terminalStatuses(refusesApprovals)

/** A session status update that ends the run. Idle alone does not end it. */
internal fun sessionEndsRun(
    status: SessionStatusView,
    refusesApprovals: Boolean = false,
): Boolean = status in terminalStatuses(refusesApprovals) && status != SessionStatusView.IDLE

/** How a turn ended: the session status and, for a failed turn, the core's words for the cause. */
internal data class TurnOutcome(
    val status: SessionStatusView,
    val failure: String? = null,
)

/** The longest failure note a run row keeps. */
internal const val MAX_FAILURE_NOTE = 300

/** The note a run row shows for a failed turn: the core's message, trimmed, or null without one. */
internal fun failureNote(message: String?): String? =
    message?.trim()?.takeIf(String::isNotEmpty)?.take(MAX_FAILURE_NOTE)

/** Maps the session status at the end of a turn to the durable run status. */
internal fun SessionStatusView.toRunStatus(): String =
    when (this) {
        SessionStatusView.AWAITING_APPROVAL -> "waiting_approval"
        SessionStatusView.PAUSED -> "blocked"
        SessionStatusView.FAILED -> "failed"
        SessionStatusView.INTERRUPTED -> "stopped"
        SessionStatusView.IDLE -> "completed"
        else -> "failed"
    }

/**
 * The mode saved on the run's session. Bypass is never saved: it is switched on in the open
 * session, so a saved Bypass schedule starts its session in Ask and [runsInBypass] turns it on.
 */
internal fun String.toCoreMode(): PermissionModeView =
    when (this) {
        "plan" -> PermissionModeView.PLAN
        "accept_edits" -> PermissionModeView.ACCEPT_EDITS
        else -> PermissionModeView.ASK
    }

/** True for a task saved in Bypass. Its run never waits for an approval. */
internal fun String.runsInBypass(): Boolean = this == "bypass"
