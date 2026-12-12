package app.tether.storage.backup

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace
import app.tether.projectarchive.toArchiveUri
import app.tether.storage.resources.byteLabel

/** The MIME type of a backup file. The app has no registered type for the extension. */
private const val BACKUP_MIME_TYPE = "application/octet-stream"

/** The Create card: the options, the save picker, and the result. */
@Composable
fun BackupCreateCard(viewModel: BackupCreateViewModel) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val saveContract = ActivityResultContracts.CreateDocument(BACKUP_MIME_TYPE)
    val saveLauncher =
        rememberLauncherForActivityResult(saveContract) { uri ->
            if (uri != null) viewModel.onPicked(uri.toArchiveUri())
        }
    val block = createBlockFor(state)
    val editing = state.step == CreateStep.Editing
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        SectionTitle(text = stringResource(R.string.backup_create_title))
        Text(
            text = stringResource(R.string.backup_create_explain),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        if (editing) {
            CreateOptions(state = state, viewModel = viewModel)
            blockText(block)?.let { InlineBanner(text = it, tone = BannerTone.Danger) }
            PrimaryButton(
                label = stringResource(R.string.backup_create_button),
                onClick = { saveLauncher.launch(viewModel.suggestedFileName()) },
                enabled = block == null && !state.loading,
            )
        }
        CreateStatus(step = state.step, onDismiss = viewModel::dismissResult)
    }
}

/** The options: chat history, the projects, and the passphrase. */
@Composable
private fun CreateOptions(
    state: BackupCreateUiState,
    viewModel: BackupCreateViewModel,
) {
    ListGroup {
        ListRow(
            title = stringResource(R.string.backup_include_history),
            trailing = {
                Switch(
                    checked = state.includeHistory,
                    onCheckedChange = viewModel::setIncludeHistory,
                )
            },
        )
    }
    SectionTitle(text = stringResource(R.string.backup_projects_title))
    ProjectRows(
        projects = state.projects.map { ProjectChoice(it.projectId, it.name, it.totalBytes) },
        selected = state.selected,
        allSelected = state.allSelected,
        onToggle = viewModel::toggleProject,
        onToggleAll = viewModel::toggleAllProjects,
    )
    ListGroup {
        ListRow(
            title = stringResource(R.string.backup_passphrase_switch),
            trailing = {
                Switch(
                    checked = state.passphraseOn,
                    onCheckedChange = viewModel::setPassphraseOn,
                )
            },
        )
    }
    if (state.passphraseOn) {
        PassphraseField(
            label = stringResource(R.string.backup_passphrase_field),
            value = state.passphrase,
            onValueChange = viewModel::setPassphrase,
        )
        PassphraseField(
            label = stringResource(R.string.backup_passphrase_confirm_field),
            value = state.confirm,
            onValueChange = viewModel::setConfirm,
        )
        Text(
            text = stringResource(R.string.backup_passphrase_warning),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}

/** One project as the backup screens list it: its id, name, and size in a backup or on disk. */
data class ProjectChoice(
    val projectId: String,
    val name: String,
    val bytes: Long,
)

/** One row per project with its size, and an "All projects" switch on top. */
@Composable
internal fun ProjectRows(
    projects: List<ProjectChoice>,
    selected: Set<String>,
    allSelected: Boolean,
    onToggle: (String) -> Unit,
    onToggleAll: () -> Unit,
) {
    ListGroup {
        if (projects.isEmpty()) {
            ListRow(title = stringResource(R.string.backup_projects_none))
            return@ListGroup
        }
        ListRow(
            title = stringResource(R.string.backup_projects_all),
            trailing = { Switch(checked = allSelected, onCheckedChange = { onToggleAll() }) },
        )
        projects.forEach { project ->
            val included = project.projectId in selected
            ListRow(
                title = project.name,
                subtitle = byteLabel(project.bytes),
                trailing = {
                    Text(
                        text =
                            stringResource(
                                if (included) {
                                    R.string.backup_project_included
                                } else {
                                    R.string.backup_project_left_out
                                },
                            ),
                        style = MaterialTheme.typography.bodySmall,
                        color = TetherTheme.colors.text2,
                    )
                },
                onClick = { onToggle(project.projectId) },
            )
        }
    }
}

/** The line that says why Create is off, or null when it can start. */
@Composable
private fun blockText(block: CreateBlock?): String? =
    when (block) {
        null -> null
        CreateBlock.NothingSelected -> stringResource(R.string.backup_block_nothing_selected)
        CreateBlock.PassphraseTooShort ->
            pluralStringResource(
                R.plurals.backup_block_too_short,
                MIN_PASSPHRASE_LENGTH,
                MIN_PASSPHRASE_LENGTH,
            )
        CreateBlock.PassphraseMismatch -> stringResource(R.string.backup_block_mismatch)
    }

/** The progress, the success summary, or the failure of a create. */
@Composable
private fun CreateStatus(
    step: CreateStep,
    onDismiss: () -> Unit,
) {
    when (step) {
        is CreateStep.Editing -> Unit
        is CreateStep.Saving ->
            Text(
                text = stringResource(R.string.backup_creating),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
        is CreateStep.Done -> {
            val summary = step.summary
            Text(
                text =
                    pluralStringResource(
                        R.plurals.backup_created,
                        summary.projectCount.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt(),
                        byteLabel(summary.bytes),
                        summary.projectCount,
                        summary.messageCount,
                    ),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
            SecondaryButton(
                label = stringResource(R.string.backup_dismiss),
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        is CreateStep.Failed -> {
            InlineBanner(text = backupFailureText(step.failure), tone = BannerTone.Danger)
            SecondaryButton(
                label = stringResource(R.string.backup_try_again),
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
