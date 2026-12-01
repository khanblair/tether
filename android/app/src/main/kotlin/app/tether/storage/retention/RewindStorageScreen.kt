package app.tether.storage.retention

import android.content.Context
import android.text.format.Formatter
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.settings.SettingsPage
import app.tether.storage.CHECKPOINT_RETENTION_OPTIONS
import app.tether.storage.ConfirmDestructiveSheet

/** The Rewind data screen: how long the saved files are kept, and the cleanup actions. */
@Composable
fun RewindStorageScreen(
    viewModel: RewindStorageViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    SettingsPage(
        title = stringResource(R.string.storage_retention_rewind_title),
        onBack = onBack,
    ) {
        RewindSummary(size = Formatter.formatShortFileSize(context, state.sizeBytes))
        SectionTitle(text = stringResource(R.string.storage_retention_keep_rewind_for))
        PeriodChoiceRow(
            choices = CHECKPOINT_RETENTION_OPTIONS,
            selectedDays = state.retention?.checkpointDays,
            periodOf = ::checkpointPeriod,
            onSelect = viewModel::chooseCheckpointDays,
        )
        RetentionNote(text = stringResource(R.string.storage_retention_prune_explainer))
        state.failure?.let { StorageFailureBanner(failure = it) }
        SectionTitle(text = stringResource(R.string.storage_retention_section_clean_up))
        RewindActions(
            canRemoveOlder = state.canRemoveOlder,
            busy = state.busy,
            onRemoveUnused = viewModel::removeUnusedData,
            onRemoveOlder = viewModel::requestRemoveOlder,
        )
        state.outcome?.let { outcome ->
            RetentionNote(text = outcomeText(outcome = outcome, context = context))
        }
    }
    val retention = state.retention
    if (state.confirmRemoveOlder && retention != null) {
        RemoveOlderSheet(
            checkpointDays = retention.checkpointDays,
            historyDays = retention.historyDays,
            busy = state.busy,
            onConfirm = viewModel::confirmRemoveOlder,
            onDismiss = viewModel::dismissRemoveOlder,
        )
    }
}

@Composable
private fun RewindSummary(size: String) {
    ListGroup {
        ListRow(
            title = stringResource(R.string.storage_retention_rewind_title),
            subtitle = stringResource(R.string.storage_retention_rewind_summary),
            trailing = {
                Text(
                    text = size,
                    style = MaterialTheme.typography.titleSmall,
                    color = TetherTheme.colors.text,
                )
            },
        )
    }
}

@Composable
private fun RewindActions(
    canRemoveOlder: Boolean,
    busy: Boolean,
    onRemoveUnused: () -> Unit,
    onRemoveOlder: () -> Unit,
) {
    ListGroup {
        ListRow(
            title = stringResource(R.string.storage_retention_remove_unused),
            subtitle = stringResource(R.string.storage_retention_remove_unused_subtitle),
            onClick = onRemoveUnused,
            enabled = !busy,
        )
        HorizontalDivider(color = TetherTheme.colors.line)
        ListRow(
            title = stringResource(R.string.storage_retention_remove_older),
            subtitle =
                stringResource(
                    if (canRemoveOlder) {
                        R.string.storage_retention_remove_older_subtitle
                    } else {
                        R.string.storage_retention_choose_time_first
                    },
                ),
            onClick = onRemoveOlder,
            enabled = canRemoveOlder && !busy,
            danger = true,
        )
    }
}

/** The confirmation for removing older Rewind data. It names the period and any chat deletion. */
@Composable
private fun RemoveOlderSheet(
    checkpointDays: Int,
    historyDays: Int,
    busy: Boolean,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val period = checkpointPeriod(checkpointDays) ?: return
    val historyChoice = historyPeriod(historyDays)
    val sessionsLine =
        if (historyChoice == null || historyChoice == RetentionPeriod.Forever) {
            emptyList()
        } else {
            listOf(
                stringResource(
                    R.string.storage_retention_remove_older_sessions,
                    stringResource(historyChoice.labelRes),
                ),
            )
        }
    ConfirmDestructiveSheet(
        title = stringResource(R.string.storage_retention_remove_older_title),
        body =
            stringResource(
                R.string.storage_retention_remove_older_body,
                stringResource(period.labelRes),
            ),
        details = sessionsLine,
        confirmLabel = stringResource(R.string.storage_retention_remove_older_confirm),
        cancelLabel = stringResource(R.string.storage_retention_cancel),
        busy = busy,
        failureText = null,
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}

@Composable
private fun outcomeText(
    outcome: RewindOutcome,
    context: Context,
): String =
    when (outcome) {
        is RewindOutcome.Removed ->
            stringResource(
                R.string.storage_retention_removed_amount,
                Formatter.formatShortFileSize(context, outcome.bytes),
            )
        RewindOutcome.NothingToRemove ->
            stringResource(
                R.string.storage_retention_nothing_to_remove,
            )
    }
