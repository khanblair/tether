package app.tether.readiness

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.TriangleAlert
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** Renders every readiness section and its actionable issues. */
@Composable
fun ReadinessRows(
    report: ReadinessReport,
    canFix: (ReadinessIssue) -> Boolean,
    onFix: (ReadinessIssue) -> Unit,
) {
    Text(
        text = readinessSummaryText(report.issues.size),
        style = MaterialTheme.typography.titleSmall,
        color = TetherTheme.colors.text,
        modifier = Modifier.padding(horizontal = TetherSpace.space4).semantics { heading() },
    )
    ReadinessSection(
        title = stringResource(R.string.readiness_section_run),
        rows = runRows(report),
    )
    ReadinessSection(
        title = stringResource(R.string.readiness_section_network),
        rows = networkRows(report),
    )
    ReadinessSection(
        title = stringResource(R.string.readiness_section_git),
        rows = gitRows(report),
    )
    ReadinessSection(
        title = stringResource(R.string.readiness_section_knowledge),
        rows = knowledgeRows(report),
    )
    ReadinessSection(
        title = stringResource(R.string.readiness_section_control),
        rows = listOf(ReadinessDetail(R.string.readiness_mode, report.mode, true)),
    )
    if (report.issues.isNotEmpty()) {
        SectionTitle(text = stringResource(R.string.readiness_issues_title))
        ListGroup {
            report.issues.forEachIndexed { index, issue ->
                if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
                ReadinessIssueRow(issue, canFix(issue), onFix)
            }
        }
    }
}

/** Loading placeholders with the same row rhythm as the report. */
@Composable
fun ReadinessSkeletonRows() {
    repeat(SKELETON_ROWS) {
        Box(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = TetherSpace.space4)
                    .height(TetherSize.touchMin)
                    .background(
                        TetherTheme.colors.surfaceSunken,
                        RoundedCornerShape(TetherRadius.sm),
                    ),
        )
    }
}

private data class ReadinessDetail(
    val titleRes: Int,
    val value: String,
    val ready: Boolean,
)

@Composable
private fun ReadinessSection(
    title: String,
    rows: List<ReadinessDetail>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        SectionTitle(text = title)
        ListGroup {
            rows.forEachIndexed { index, row ->
                if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
                ListRow(
                    title = stringResource(row.titleRes),
                    subtitle = row.value,
                    leading = { ReadinessMark(row.ready) },
                )
            }
        }
    }
}

@Composable
private fun ReadinessIssueRow(
    issue: ReadinessIssue,
    fixable: Boolean,
    onFix: (ReadinessIssue) -> Unit,
) {
    ListRow(
        title = issue.text,
        subtitle = issue.fix,
        leading = { ReadinessMark(false) },
        trailing =
            if (fixable) {
                {
                    TetherTextButton(
                        label = stringResource(R.string.readiness_fix),
                        onClick = { onFix(issue) },
                    )
                }
            } else {
                null
            },
    )
}

@Composable
private fun ReadinessMark(ready: Boolean) {
    TetherIcon(
        icon = if (ready) TetherIcons.CircleCheck else TetherIcons.TriangleAlert,
        contentDescription = null,
        tint = if (ready) TetherTheme.colors.success else TetherTheme.colors.warning,
        size = TetherSize.iconS,
    )
}

@Composable
private fun readinessSummaryText(issueCount: Int): String =
    when (val summary = readinessSummary(issueCount)) {
        ReadinessSummary.Ready -> stringResource(R.string.readiness_ready)
        is ReadinessSummary.NeedsFixes ->
            pluralStringResource(R.plurals.readiness_things_to_fix, summary.count, summary.count)
    }

@Composable
private fun runRows(report: ReadinessReport): List<ReadinessDetail> =
    listOf(
        ReadinessDetail(
            R.string.readiness_linux,
            linuxText(report.linux),
            report.linux == LinuxReadiness.Ready,
        ),
        ReadinessDetail(
            R.string.readiness_sandbox_packs,
            report.sandboxPrograms.orNone(),
            true,
        ),
        ReadinessDetail(
            R.string.readiness_ci,
            stringResource(R.string.readiness_not_configured),
            true,
        ),
    )

@Composable
private fun networkRows(report: ReadinessReport): List<ReadinessDetail> =
    listOf(
        ReadinessDetail(
            R.string.readiness_network_access,
            when (report.linuxNetwork) {
                true -> stringResource(R.string.readiness_on)
                false -> stringResource(R.string.readiness_off)
                null -> stringResource(R.string.readiness_unknown)
            },
            report.linuxNetwork == true,
        ),
    )

@Composable
private fun gitRows(report: ReadinessReport): List<ReadinessDetail> =
    listOf(
        ReadinessDetail(
            R.string.readiness_repository,
            if (report.repository) {
                report.branch ?: stringResource(R.string.readiness_branch_unknown)
            } else {
                stringResource(R.string.readiness_no_repository)
            },
            report.repository,
        ),
        ReadinessDetail(
            R.string.readiness_remote,
            report.remote ?: stringResource(R.string.readiness_none),
            report.remote != null,
        ),
        ReadinessDetail(
            R.string.readiness_github,
            report.githubUser?.let {
                stringResource(R.string.readiness_signed_in_as, it)
            } ?: stringResource(R.string.readiness_not_signed_in),
            report.githubUser != null,
        ),
        ReadinessDetail(
            R.string.readiness_identity,
            if (report.identitySet) {
                stringResource(R.string.readiness_set)
            } else {
                stringResource(R.string.readiness_not_set)
            },
            report.identitySet,
        ),
    )

@Composable
private fun knowledgeRows(report: ReadinessReport): List<ReadinessDetail> =
    listOf(
        ReadinessDetail(
            R.string.readiness_skills,
            stringResource(R.string.readiness_skill_count, report.skills),
            true,
        ),
        ReadinessDetail(
            R.string.readiness_memory,
            stringResource(R.string.readiness_loaded_at_session_start),
            true,
        ),
        ReadinessDetail(
            R.string.readiness_vault,
            stringResource(R.string.readiness_loaded_at_session_start),
            true,
        ),
    )

@Composable
private fun linuxText(linux: LinuxReadiness): String =
    when (linux) {
        LinuxReadiness.NotSetUp -> stringResource(R.string.readiness_linux_not_set_up)
        LinuxReadiness.Ready -> stringResource(R.string.readiness_linux_ready)
        LinuxReadiness.NeedsRepair -> stringResource(R.string.readiness_linux_needs_repair)
    }

@Composable
private fun List<String>.orNone(): String =
    joinToString(", ").ifEmpty { stringResource(R.string.readiness_none) }

private const val SKELETON_ROWS = 5
