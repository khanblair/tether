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
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.ProjectStorage

/** The Sessions and history screen: how long chats are kept, and the space each project takes. */
@Composable
fun HistoryStorageScreen(
    viewModel: HistoryStorageViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    SettingsPage(
        title = stringResource(R.string.storage_retention_history_title),
        onBack = onBack,
    ) {
        Text(
            text = stringResource(R.string.storage_retention_history_intro),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        SectionTitle(text = stringResource(R.string.storage_retention_keep_history_for))
        PeriodChoiceRow(
            choices = historyChoicesInOrder(),
            selectedDays = state.retention?.historyDays,
            periodOf = ::historyPeriod,
            onSelect = viewModel::chooseHistoryDays,
        )
        state.failure?.let { StorageFailureBanner(failure = it) }
        SectionTitle(text = stringResource(R.string.storage_retention_space_by_project))
        ProjectSpaceList(
            projects = state.projects,
            loaded = state.retention != null,
            context = context,
        )
        RetentionNote(text = stringResource(R.string.storage_retention_projects_note))
    }
    state.pendingDays?.let { days ->
        ShorterHistorySheet(
            days = days,
            onConfirm = viewModel::confirmShorterChoice,
            onDismiss = viewModel::dismissShorterChoice,
        )
    }
}

@Composable
private fun ProjectSpaceList(
    projects: List<ProjectStorage>,
    loaded: Boolean,
    context: Context,
) {
    when {
        !loaded -> Unit
        projects.isEmpty() ->
            RetentionNote(
                text = stringResource(R.string.storage_retention_projects_empty),
            )
        else ->
            ListGroup {
                projects.forEachIndexed { index, project ->
                    if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
                    ListRow(
                        title = project.name,
                        trailing = {
                            Text(
                                text = Formatter.formatShortFileSize(context, project.historyBytes),
                                style = MaterialTheme.typography.labelMedium,
                                color = TetherTheme.colors.text2,
                            )
                        },
                    )
                }
            }
    }
}

/** The confirmation for a shorter chat history choice. It only opens when the choice is shorter. */
@Composable
private fun ShorterHistorySheet(
    days: Int,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val period = historyPeriod(days)?.labelRes ?: return
    val periodText = stringResource(period)
    ConfirmDestructiveSheet(
        title = stringResource(R.string.storage_retention_delete_old_title),
        body = stringResource(R.string.storage_retention_delete_old_body, periodText),
        details = emptyList(),
        confirmLabel = stringResource(R.string.storage_retention_keep_only, periodText),
        cancelLabel = stringResource(R.string.storage_retention_cancel),
        busy = false,
        failureText = null,
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}
