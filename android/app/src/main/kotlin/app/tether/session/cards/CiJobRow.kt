package app.tether.session.cards

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.CiJobUi
import app.tether.session.agent.CiRunProgressUi

internal enum class CiJobStatusLabel {
    Queued,
    Running,
    Passed,
    Failed,
    Cancelled,
}

internal data class CiJobListUi(
    val visibleJobs: List<CiJobUi>,
    val remainingCount: Int,
)

internal const val MAX_VISIBLE_CI_JOBS = 6

internal fun CiJobUi.statusLabel(): CiJobStatusLabel =
    when {
        conclusion.equals("skipped", ignoreCase = true) ||
            conclusion.equals("cancelled", ignoreCase = true) -> CiJobStatusLabel.Cancelled
        conclusion.equals("success", ignoreCase = true) -> CiJobStatusLabel.Passed
        conclusion != null -> CiJobStatusLabel.Failed
        status.equals("running", ignoreCase = true) ||
            status.equals("in_progress", ignoreCase = true) -> CiJobStatusLabel.Running
        else -> CiJobStatusLabel.Queued
    }

internal fun CiRunProgressUi.jobListUi(): CiJobListUi =
    CiJobListUi(
        visibleJobs = jobs.take(MAX_VISIBLE_CI_JOBS),
        remainingCount = (jobs.size - MAX_VISIBLE_CI_JOBS).coerceAtLeast(0),
    )

@Composable
internal fun CiJobRows(jobList: CiJobListUi) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        jobList.visibleJobs.forEach { job -> CiJobRow(job) }
        if (jobList.remainingCount > 0) {
            Text(
                text =
                    pluralStringResource(
                        R.plurals.ci_jobs_more,
                        jobList.remainingCount,
                        jobList.remainingCount,
                    ),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text3,
            )
        }
    }
}

@Composable
private fun CiJobRow(job: CiJobUi) {
    val statusLabel = job.statusLabel()
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = job.name,
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(TetherSpace.space2))
        Text(
            text = stringResource(statusLabel.stringRes()),
            style = MaterialTheme.typography.labelSmall,
            color = statusLabel.color(),
        )
    }
}

@StringRes
private fun CiJobStatusLabel.stringRes(): Int =
    when (this) {
        CiJobStatusLabel.Queued -> R.string.ci_job_status_queued
        CiJobStatusLabel.Running -> R.string.ci_job_status_running
        CiJobStatusLabel.Passed -> R.string.ci_job_status_passed
        CiJobStatusLabel.Failed -> R.string.ci_job_status_failed
        CiJobStatusLabel.Cancelled -> R.string.ci_job_status_cancelled
    }

@Composable
private fun CiJobStatusLabel.color() =
    if (this == CiJobStatusLabel.Failed) TetherTheme.colors.danger else TetherTheme.colors.text2
