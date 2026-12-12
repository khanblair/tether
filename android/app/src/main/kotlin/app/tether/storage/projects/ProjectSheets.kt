package app.tether.storage.projects

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.DangerButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.DeleteFiles
import app.tether.storage.ProjectStorage
import app.tether.storage.archive.ArchiveSheetDeps
import app.tether.storage.archive.ArchiveToFileHost
import app.tether.storage.archive.RestoreFromFileHost

/**
 * The sheet for the open project: its actions, the confirmation for the chosen step, or the
 * archive and restore sheets. [onFlowFinished] gets the snackbar text, or null, when one of those
 * sheets is done.
 */
@Composable
fun ProjectSheet(
    state: ProjectsStorageState,
    onChoose: (ProjectSheetStep) -> Unit,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    archive: ArchiveSheetDeps,
    onFlowFinished: (String?) -> Unit,
) {
    val project = state.selected ?: return
    val busy = state.busyProjectId == project.projectId
    when (state.step) {
        ProjectSheetStep.Actions -> ProjectActionsSheet(project, onChoose, onDismiss)
        ProjectSheetStep.ArchiveToFile ->
            key(state.step) {
                ArchiveToFileHost(project, archive, onFlowFinished, onDismiss)
            }
        ProjectSheetStep.RestoreFromFile ->
            key(state.step) {
                RestoreFromFileHost(project, archive, onFlowFinished, onDismiss)
            }
        ProjectSheetStep.ConfirmKeep, ProjectSheetStep.ConfirmDelete ->
            key(state.step) {
                ProjectConfirmSheet(
                    project = project,
                    step = state.step,
                    busy = busy,
                    failure = state.failure,
                    onConfirm = onConfirm,
                    onDismiss = onDismiss,
                )
            }
    }
}

/**
 * The actions for a project. A project in the app's folder has Archive to file (or Restore from
 * file when it is archived) and Delete project. A project in a folder the user chose has Remove
 * from Tether and Delete files too.
 */
@Composable
private fun ProjectActionsSheet(
    project: ProjectStorage,
    onChoose: (ProjectSheetStep) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = project.name, onDismiss = onDismiss) {
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = projectDetail(project),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
            if (project.inPrivateStorage) {
                if (project.isArchived) {
                    SecondaryButton(
                        label = stringResource(R.string.restore_file_action),
                        onClick = { onChoose(ProjectSheetStep.RestoreFromFile) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    SecondaryButton(
                        label = stringResource(R.string.archive_file_action),
                        onClick = { onChoose(ProjectSheetStep.ArchiveToFile) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                DangerButton(
                    label = stringResource(R.string.storage_projects_action_delete),
                    onClick = { onChoose(ProjectSheetStep.ConfirmDelete) },
                    modifier = Modifier.fillMaxWidth(),
                )
            } else {
                Text(
                    text = stringResource(R.string.storage_projects_folder_note),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
                SecondaryButton(
                    label = stringResource(R.string.storage_projects_action_remove),
                    onClick = { onChoose(ProjectSheetStep.ConfirmKeep) },
                    modifier = Modifier.fillMaxWidth(),
                )
                TetherTextButton(
                    label = stringResource(R.string.storage_cancel),
                    onClick = onDismiss,
                    modifier = Modifier.fillMaxWidth(),
                )
                DangerButton(
                    label = stringResource(R.string.storage_projects_action_delete_files),
                    onClick = { onChoose(ProjectSheetStep.ConfirmDelete) },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

/**
 * The confirmation for a delete. Keeping the files needs no typing. Deleting needs the project
 * name typed, through [ConfirmDestructiveSheet].
 */
@Composable
private fun ProjectConfirmSheet(
    project: ProjectStorage,
    step: ProjectSheetStep,
    busy: Boolean,
    failure: ProjectDeleteFailure?,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val files = filesFor(step) ?: return
    val texts = confirmTexts(project, files)
    ConfirmDestructiveSheet(
        title = texts.title,
        body = texts.body,
        details = texts.details,
        confirmLabel = texts.confirm,
        cancelLabel = stringResource(R.string.storage_cancel),
        busy = busy,
        failureText = failureText(failure),
        onConfirm = onConfirm,
        onDismiss = onDismiss,
        requiredText = requiredConfirmation(project, files),
    )
}

/** The words of one confirmation sheet. */
private class ConfirmTexts(
    val title: String,
    val body: String,
    val details: List<String>,
    val confirm: String,
)

@Composable
private fun confirmTexts(
    project: ProjectStorage,
    files: DeleteFiles,
): ConfirmTexts {
    val context = LocalContext.current
    val name = project.name
    val folderSize = Formatter.formatShortFileSize(context, project.filesBytes)
    val sessions = sessionCountInt(project.sessionCount)
    val sessionsText = pluralStringResource(R.plurals.storage_projects_sessions, sessions, sessions)
    return when {
        files == DeleteFiles.Keep ->
            ConfirmTexts(
                title = stringResource(R.string.storage_projects_remove_title, name),
                body = stringResource(R.string.storage_projects_remove_body),
                details =
                    listOf(
                        stringResource(R.string.storage_projects_remove_removes, sessionsText),
                        stringResource(R.string.storage_projects_remove_stays),
                    ),
                confirm = stringResource(R.string.storage_projects_remove_confirm),
            )
        project.isArchived -> archivedDeleteTexts(project)
        project.inPrivateStorage ->
            ConfirmTexts(
                title = stringResource(R.string.storage_projects_delete_title, name),
                body = stringResource(R.string.storage_projects_delete_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_projects_delete_removes,
                            folderSize,
                            sessionsText,
                        ),
                        stringResource(R.string.storage_projects_delete_stays),
                    ),
                confirm = stringResource(R.string.storage_projects_action_delete),
            )
        else ->
            ConfirmTexts(
                title = stringResource(R.string.storage_projects_delete_files_title, name),
                body = stringResource(R.string.storage_projects_delete_files_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_projects_delete_files_removes,
                            folderSize,
                            sessionsText,
                        ),
                        stringResource(R.string.storage_projects_delete_files_stays),
                    ),
                confirm = stringResource(R.string.storage_projects_delete_files_confirm),
            )
    }
}

/** The delete sheet for an archived project: no files are on the phone, only the history goes. */
@Composable
private fun archivedDeleteTexts(project: ProjectStorage): ConfirmTexts {
    val sessions = sessionCountInt(project.sessionCount)
    val history = Formatter.formatShortFileSize(LocalContext.current, project.historyBytes)
    return ConfirmTexts(
        title = stringResource(R.string.storage_projects_delete_title, project.name),
        body = stringResource(R.string.archive_file_delete_archived_body),
        details =
            listOf(
                pluralStringResource(
                    R.plurals.archive_file_delete_archived_removes,
                    sessions,
                    sessions,
                    history,
                ),
                stringResource(R.string.archive_file_delete_archived_stays),
            ),
        confirm = stringResource(R.string.storage_projects_action_delete),
    )
}

@Composable
private fun failureText(failure: ProjectDeleteFailure?): String? =
    when (failure) {
        null -> null
        ProjectDeleteFailure.Busy -> stringResource(R.string.storage_projects_busy)
        ProjectDeleteFailure.Other -> stringResource(R.string.storage_projects_failed)
    }
