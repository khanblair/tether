package app.tether.storage.archive

import android.content.Context
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.projectarchive.ProgressWithText
import app.tether.projectarchive.toArchiveUri
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.DeleteFiles
import app.tether.storage.NotArchived
import app.tether.storage.ProjectStorage
import app.tether.storage.projects.requiredConfirmation
import java.util.UUID

private const val ZIP_MIME_TYPE = "application/zip"

/**
 * The Archive to file sheet for [project]. It owns its view model and the save picker. [onFinished]
 * runs once when the sheet is done: with the snackbar text after an archive, with null after a
 * failure the person has read.
 */
@Composable
fun ArchiveToFileHost(
    project: ProjectStorage,
    deps: ArchiveSheetDeps,
    onFinished: (String?) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val key = remember { "archive-${project.projectId}-${UUID.randomUUID()}" }
    val archive: ArchiveToFileViewModel =
        viewModel(
            key = key,
            factory =
                viewModelFactory {
                    initializer {
                        ArchiveToFileViewModel(
                            projectId = project.projectId,
                            projectName = project.name,
                            storage = deps.storage,
                            projects = deps.projectArchive,
                            files = deps.files,
                        )
                    }
                },
        )
    val picker =
        rememberLauncherForActivityResult(
            ActivityResultContracts.CreateDocument(ZIP_MIME_TYPE),
        ) { uri -> uri?.let { archive.onDestinationChosen(it.toArchiveUri()) } }
    val state by archive.state.collectAsStateWithLifecycle()
    val step = state.step
    LaunchedEffect(step) {
        if (step is ArchiveToFileStep.Done) {
            onFinished(
                context.getString(
                    R.string.archive_file_done,
                    state.projectName,
                    Formatter.formatShortFileSize(context, step.freedBytes),
                ),
            )
        }
    }
    val close: () -> Unit = {
        archive.onClose()
        onDismiss()
    }
    val requiredName = requiredConfirmation(project, DeleteFiles.Delete).orEmpty()
    if (step is ArchiveToFileStep.Confirm) {
        ArchiveConfirmSheet(
            state = state,
            step = step,
            requiredName = requiredName,
            onRemove = archive::onRemoveFiles,
            onDismiss = close,
        )
    } else {
        TetherSheet(title = stringResource(R.string.archive_file_title), onDismiss = close) {
            when (step) {
                ArchiveToFileStep.Explain ->
                    ExplainContent(
                        includeIgnored = state.includeIgnored,
                        onIncludeIgnoredChange = archive::onIncludeIgnoredChange,
                        onChoose = { picker.launch(state.suggestedName) },
                        onCancel = close,
                    )
                ArchiveToFileStep.Saving -> SavingContent(onCancel = close)
                is ArchiveToFileStep.Failed ->
                    FailedContent(problem = step.problem, onClose = { onFinished(null) })
                is ArchiveToFileStep.Done, is ArchiveToFileStep.Confirm -> Unit
            }
        }
    }
}

/** The first step: what the archive does, the include switch, and the save button. */
@Composable
private fun ExplainContent(
    includeIgnored: Boolean,
    onIncludeIgnoredChange: (Boolean) -> Unit,
    onChoose: () -> Unit,
    onCancel: () -> Unit,
) {
    Column(
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    ) {
        Text(
            text = stringResource(R.string.archive_file_explain),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        IncludeIgnoredSwitch(checked = includeIgnored, onChange = onIncludeIgnoredChange)
        Text(
            text = stringResource(R.string.archive_file_include_help),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text3,
        )
        PrimaryButton(
            label = stringResource(R.string.archive_file_choose),
            onClick = onChoose,
            modifier = Modifier.fillMaxWidth(),
        )
        TetherTextButton(label = stringResource(R.string.archive_file_cancel), onClick = onCancel)
    }
}

/** The switch row. The whole row is the touch target, at least 48 dp tall. */
@Composable
private fun IncludeIgnoredSwitch(
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .toggleable(
                    value = checked,
                    role = Role.Switch,
                    onValueChange = onChange,
                ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.archive_file_include_ignored),
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text,
            modifier = Modifier.weight(1f),
        )
        Switch(checked = checked, onCheckedChange = null)
    }
}

/** The progress line while the zip is written and checked. Cancel stops it at the next step. */
@Composable
private fun SavingContent(onCancel: () -> Unit) {
    Column(
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    ) {
        ProgressWithText(text = stringResource(R.string.archive_file_saving))
        SecondaryButton(
            label = stringResource(R.string.archive_file_cancel),
            onClick = onCancel,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** The reason the archive stopped, and Close. The project is untouched. */
@Composable
private fun FailedContent(
    problem: ArchiveProblem,
    onClose: () -> Unit,
) {
    Column(
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    ) {
        InlineBanner(text = stringResource(problem.messageRes()), tone = BannerTone.Danger)
        SecondaryButton(
            label = stringResource(R.string.archive_file_close),
            onClick = onClose,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** The confirmation before the files leave the phone. The typed project name gates the button. */
@Composable
private fun ArchiveConfirmSheet(
    state: ArchiveToFileUiState,
    step: ArchiveToFileStep.Confirm,
    requiredName: String,
    onRemove: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val savedSize = Formatter.formatShortFileSize(context, step.savedBytes)
    val removed = removedLine(step.verify.files, step.verify.bytes, context)
    ConfirmDestructiveSheet(
        title = stringResource(R.string.archive_file_remove_title),
        body =
            stringResource(
                R.string.archive_file_remove_body,
                step.savedName,
                savedSize,
            ),
        details = confirmDetails(removed, step.verify.notArchived, context),
        confirmLabel = stringResource(R.string.archive_file_remove_confirm),
        cancelLabel = stringResource(R.string.archive_file_cancel),
        busy = state.removing,
        failureText = null,
        onConfirm = onRemove,
        onDismiss = onDismiss,
        requiredText = requiredName,
    )
}

/** "This removes: N files, size from the project folder." */
@Composable
private fun removedLine(
    files: Long,
    bytes: Long,
    context: Context,
): String {
    val count = files.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()
    return pluralStringResource(
        R.plurals.archive_file_removes,
        count,
        count,
        Formatter.formatShortFileSize(context, bytes),
    )
}

/** The confirmation lines in order: what goes, what is not in the file, and what stays. */
@Composable
private fun confirmDetails(
    removed: String,
    notArchived: List<NotArchived>,
    context: Context,
): List<String> {
    val summary = summarizeNotArchived(notArchived)
    val lines = mutableListOf(removed)
    if (summary.shown.isNotEmpty()) {
        lines += stringResource(R.string.archive_file_not_in_file)
        summary.shown.forEach { entry ->
            lines +=
                stringResource(
                    R.string.archive_file_entry,
                    entry.path,
                    Formatter.formatShortFileSize(context, entry.bytes),
                )
        }
        if (summary.hasMore) lines += stringResource(R.string.archive_file_entry_more)
    }
    lines += stringResource(R.string.archive_file_stays)
    return lines
}

/** The words for a failed archive step. */
internal fun ArchiveProblem.messageRes(): Int =
    when (this) {
        ArchiveProblem.Busy -> R.string.archive_file_busy
        ArchiveProblem.Changed -> R.string.archive_file_changed
        ArchiveProblem.NotChecked -> R.string.archive_file_not_checked
        ArchiveProblem.Other -> R.string.archive_file_failed
    }
