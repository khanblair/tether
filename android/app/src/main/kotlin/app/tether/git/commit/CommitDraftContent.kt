package app.tether.git.commit

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.git.GitFailure
import app.tether.git.messageRes

private const val FIELD_MIN_LINES = 4
private const val FIELD_MAX_LINES = 12
private const val MAX_SHOWN_FINDINGS = 5

/**
 * The commit sheet body. It holds no state of its own: [state] comes in, and every change goes
 * out through a callback. Commit is off until [CommitDraftUiState.canCommit] is true.
 */
@Composable
fun CommitDraftContent(
    state: CommitDraftUiState,
    onMessageChange: (String) -> Unit,
    onRetry: () -> Unit,
    onCommit: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        if (state.phase == DraftPhase.Loading) {
            DraftLoading()
        } else {
            if (state.phase == DraftPhase.Failed) {
                InlineBanner(
                    text = stringResource(R.string.commit_draft_failed),
                    tone = BannerTone.Warning,
                    actionLabel = stringResource(R.string.commit_draft_retry),
                    onAction = onRetry,
                )
            }
            CommitMessageField(state = state, onMessageChange = onMessageChange)
            state.findings.forEach { finding -> FindingBanner(finding) }
            state.commitFailure?.let { failure ->
                CommitFailureBlock(failure = failure, findings = state.commitFindings)
            }
            if (state.checkFailed) {
                InlineBanner(
                    text = stringResource(R.string.commit_draft_check_failed),
                    tone = BannerTone.Danger,
                )
            }
            if (state.phase == DraftPhase.Ready && state.message.isBlank()) {
                Text(
                    text = stringResource(R.string.commit_draft_empty),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
        }
        PrimaryButton(
            label = stringResource(R.string.commit_draft_commit),
            onClick = onCommit,
            modifier = Modifier.fillMaxWidth(),
            enabled = state.canCommit,
            loading = state.committing,
        )
    }
}

/** Why the commit did not happen, then the first quality findings that blocked it. */
@Composable
private fun CommitFailureBlock(
    failure: GitFailure,
    findings: List<String>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        InlineBanner(text = stringResource(failure.messageRes()), tone = BannerTone.Danger)
        findings.take(MAX_SHOWN_FINDINGS).forEach { finding ->
            Text(
                text = finding,
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        }
        val hidden = findings.size - MAX_SHOWN_FINDINGS
        if (hidden > 0) {
            Text(
                text = pluralStringResource(R.plurals.commit_draft_more_findings, hidden, hidden),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        }
    }
}

@Composable
private fun CommitMessageField(
    state: CommitDraftUiState,
    onMessageChange: (String) -> Unit,
) {
    TetherTextField(
        value = state.message,
        onValueChange = onMessageChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.commit_draft_field_label)) },
        supportingText = { Text(stringResource(R.string.commit_draft_field_help)) },
        isError = state.findings.any { it.blocking },
        minLines = FIELD_MIN_LINES,
        maxLines = FIELD_MAX_LINES,
    )
}

@Composable
private fun FindingBanner(finding: CommitFinding) {
    InlineBanner(
        text = finding.message,
        tone = if (finding.blocking) BannerTone.Danger else BannerTone.Warning,
        title = stringResource(R.string.commit_draft_finding_line, finding.line),
    )
}

@Composable
private fun DraftLoading() {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        Text(
            text = stringResource(R.string.commit_draft_loading),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        SkeletonLine(Modifier.fillMaxWidth())
        SkeletonLine(Modifier.fillMaxWidth().padding(end = TetherSpace.space12))
    }
}

@Composable
private fun SkeletonLine(modifier: Modifier) {
    Box(
        modifier =
            modifier
                .height(TetherSpace.space4)
                .clip(RoundedCornerShape(TetherRadius.xs))
                .background(TetherTheme.colors.surfaceSunken),
    )
}
