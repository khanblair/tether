package app.tether.session.cards

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.CiRunProgressUi

/** The text shown under a live CI tool call. */
@Composable
fun CiRunProgressLine(
    progress: CiRunProgressUi,
    modifier: Modifier = Modifier,
) {
    if (progress.jobs.isEmpty()) {
        Text(
            text = progress.statusText(),
            style = MaterialTheme.typography.bodySmall,
            modifier = modifier,
        )
    } else {
        Column(
            modifier = modifier,
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
        ) {
            Text(text = progress.statusText(), style = MaterialTheme.typography.bodySmall)
            CiJobRows(progress.jobListUi())
        }
    }
}

/** Formats the progress event for the CI card. */
@Composable
fun CiRunProgressUi.statusText(): String =
    when {
        status in QUEUED_STATUSES -> stringResource(R.string.ci_status_queued)
        status == IN_PROGRESS_STATUS ->
            stringResource(R.string.ci_status_running, formatElapsed(elapsedMs))
        conclusion.equals(SUCCESS_CONCLUSION, ignoreCase = true) ->
            stringResource(R.string.ci_status_passed)
        conclusion != null -> stringResource(R.string.ci_status_failed, conclusion)
        else -> stringResource(R.string.ci_status_unknown, status)
    }

/** Formats milliseconds as minutes and seconds for a running CI call. */
fun formatElapsed(elapsedMs: ULong): String {
    val totalSeconds = elapsedMs / MILLIS_PER_SECOND
    val minutes = totalSeconds / SECONDS_PER_MINUTE
    val seconds = totalSeconds % SECONDS_PER_MINUTE
    return "$minutes:${seconds.toString().padStart(TWO_DIGITS, '0')}"
}

private const val IN_PROGRESS_STATUS = "in_progress"
private const val SUCCESS_CONCLUSION = "success"
private const val MILLIS_PER_SECOND = 1_000uL
private const val SECONDS_PER_MINUTE = 60uL
private const val TWO_DIGITS = 2
private val QUEUED_STATUSES = setOf("queued", "requested", "waiting", "pending")
