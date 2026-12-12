package app.tether.storage.archive

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSpace
import app.tether.projectarchive.ProgressWithText
import app.tether.projectarchive.toArchiveUri
import app.tether.storage.ProjectStorage
import java.util.UUID

private val ZIP_TYPES = arrayOf("application/zip", "application/x-zip-compressed")

/**
 * The Restore from file sheet for [project]. It opens the file picker when it appears. A picker
 * cancel closes the sheet. [onFinished] runs once: with the snackbar text after a restore, with
 * null after a failure the person has read, so the list reloads.
 */
@Composable
fun RestoreFromFileHost(
    project: ProjectStorage,
    deps: ArchiveSheetDeps,
    onFinished: (String?) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val key = remember { "restore-${project.projectId}-${UUID.randomUUID()}" }
    val restore: RestoreArchiveViewModel =
        viewModel(
            key = key,
            factory =
                viewModelFactory {
                    initializer {
                        RestoreArchiveViewModel(
                            projectId = project.projectId,
                            projectName = project.name,
                            storage = deps.storage,
                            files = deps.files,
                        )
                    }
                },
        )
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri == null) onDismiss() else restore.onPicked(uri.toArchiveUri())
        }
    var pickerOpened by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (!pickerOpened) {
            pickerOpened = true
            picker.launch(ZIP_TYPES)
        }
    }
    val state by restore.state.collectAsStateWithLifecycle()
    val step = state.step
    LaunchedEffect(step) {
        if (step == RestoreStep.Restored) {
            onFinished(context.getString(R.string.restore_file_restored, state.projectName))
        }
    }
    TetherSheet(title = stringResource(R.string.restore_file_title), onDismiss = onDismiss) {
        when (step) {
            RestoreStep.Waiting -> WaitingContent(onCancel = onDismiss)
            RestoreStep.Restoring -> RestoringContent()
            RestoreStep.Restored -> Unit
            is RestoreStep.Failed ->
                FailedRestoreContent(problem = step.problem, onClose = { onFinished(null) })
        }
    }
}

/** While the picker is open: what file is needed, and Cancel. */
@Composable
private fun WaitingContent(onCancel: () -> Unit) {
    Column(
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    ) {
        Text(
            text = stringResource(R.string.restore_file_waiting),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        SecondaryButton(
            label = stringResource(R.string.archive_file_cancel),
            onClick = onCancel,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** The progress line while the zip is copied in and the files are put back. */
@Composable
private fun RestoringContent() {
    Column(
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    ) {
        ProgressWithText(text = stringResource(R.string.restore_file_restoring))
    }
}

/** The reason the restore stopped, and Close. */
@Composable
private fun FailedRestoreContent(
    problem: RestoreProblem,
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

/** The words for a failed restore. */
private fun RestoreProblem.messageRes(): Int =
    when (this) {
        RestoreProblem.Mismatch -> R.string.restore_file_mismatch
        RestoreProblem.NotArchived, RestoreProblem.Other -> R.string.restore_file_failed
    }
