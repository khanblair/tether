package app.tether.home

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.SessionState

/** The state part of a session row: "Running", "Needs approval", "Done · 3 min ago". */
@Composable
internal fun sessionStateText(
    session: SessionSummary,
    now: Long,
): String {
    val ago = relativeTime(now, session.updatedAt).text()
    val pullRequest = session.pullRequest
    return when (session.state) {
        SessionState.Running -> stringResource(R.string.drawer_state_running)
        SessionState.Waiting -> stringResource(R.string.drawer_state_waiting)
        SessionState.Failed -> stringResource(R.string.drawer_state_stopped, ago)
        SessionState.Done ->
            if (pullRequest != null) {
                stringResource(R.string.drawer_state_pr, pullRequest)
            } else {
                stringResource(R.string.drawer_state_done, ago)
            }
        SessionState.Idle -> ago
    }
}

/** The row subtitle of a flat session list: the project, then the state. */
@Composable
internal fun sessionSubtitle(
    session: SessionSummary,
    now: Long,
): String =
    stringResource(
        R.string.drawer_session_subtitle,
        session.projectName,
        sessionStateText(session, now),
    )
