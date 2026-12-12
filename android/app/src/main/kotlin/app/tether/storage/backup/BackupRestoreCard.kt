package app.tether.storage.backup

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace
import app.tether.projectarchive.toArchiveUri
import app.tether.storage.ConfirmDestructiveSheet
import java.time.ZoneId

/** The Restore card: pick a file, check it, choose projects, confirm, then stage. */
@Composable
fun BackupRestoreCard(viewModel: BackupRestoreViewModel) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val openContract = ActivityResultContracts.OpenDocument()
    val openLauncher =
        rememberLauncherForActivityResult(openContract) { uri ->
            if (uri != null) viewModel.onPicked(uri.toArchiveUri())
        }
    var confirming by rememberSaveable { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        SectionTitle(text = stringResource(R.string.backup_restore_title))
        Text(
            text = stringResource(R.string.backup_restore_explain),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        RestoreBody(
            state = state,
            viewModel = viewModel,
            onChoose = { openLauncher.launch(arrayOf("*/*")) },
            onAskConfirm = { confirming = true },
        )
    }
    if (confirming) {
        ConfirmDestructiveSheet(
            title = stringResource(R.string.backup_restore_sheet_title),
            body = stringResource(R.string.backup_restore_sheet_body),
            details = emptyList(),
            confirmLabel = stringResource(R.string.backup_restore_button),
            cancelLabel = stringResource(R.string.storage_cancel),
            busy = state.step == RestoreStep.Reading,
            failureText = null,
            onConfirm = {
                confirming = false
                viewModel.confirmRestore()
            },
            onDismiss = { confirming = false },
            requiredText = stringResource(R.string.backup_restore_word),
        )
    }
}

/** The part of the card that changes with the step. */
@Composable
private fun RestoreBody(
    state: BackupRestoreUiState,
    viewModel: BackupRestoreViewModel,
    onChoose: () -> Unit,
    onAskConfirm: () -> Unit,
) {
    when (val step = state.step) {
        is RestoreStep.Pick ->
            PrimaryButton(
                label = stringResource(R.string.backup_restore_pick),
                onClick = onChoose,
            )
        is RestoreStep.Reading ->
            Text(
                text = stringResource(R.string.backup_reading),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
        is RestoreStep.NeedPassphrase -> PassphraseStep(step.wrong, state.passphrase, viewModel)
        is RestoreStep.Preview -> PreviewStep(step.preview, state, viewModel, onAskConfirm)
        is RestoreStep.Staged ->
            StagedStep(onCancel = viewModel::cancel)
        is RestoreStep.Failed ->
            FailedStep(failure = step.failure, onRetry = viewModel::startOver)
    }
}

/** The passphrase for an encrypted backup. A wrong try keeps the field. */
@Composable
private fun PassphraseStep(
    wrong: Boolean,
    passphrase: String,
    viewModel: BackupRestoreViewModel,
) {
    Text(
        text = stringResource(R.string.backup_passphrase_prompt),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
    PassphraseField(
        label = stringResource(R.string.backup_passphrase_field),
        value = passphrase,
        onValueChange = viewModel::setPassphrase,
    )
    if (wrong) {
        InlineBanner(
            text = backupFailureText(BackupFailure.WrongPassphrase),
            tone = BannerTone.Danger,
        )
    }
    PrimaryButton(
        label = stringResource(R.string.backup_passphrase_submit),
        onClick = viewModel::submitPassphrase,
        enabled = passphrase.isNotEmpty(),
    )
}

/** What the backup holds, the projects to restore, missing keys, and the warning. */
@Composable
private fun PreviewStep(
    preview: BackupPreview,
    state: BackupRestoreUiState,
    viewModel: BackupRestoreViewModel,
    onAskConfirm: () -> Unit,
) {
    Text(
        text =
            stringResource(
                R.string.backup_preview_created,
                formatBackupDate(preview.createdAtMs, ZoneId.systemDefault()),
            ),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
    Text(
        text = stringResource(R.string.backup_preview_app, preview.appVersion),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    Text(
        text =
            pluralStringResource(
                R.plurals.backup_preview_contents,
                preview.sessionCount.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt(),
                preview.sessionCount,
                preview.messageCount,
            ),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    SectionTitle(text = stringResource(R.string.backup_preview_projects))
    ProjectRows(
        projects = preview.projects.map { ProjectChoice(it.projectId, it.name, it.bytes) },
        selected = state.selected,
        allSelected = state.allSelected,
        onToggle = viewModel::toggleProject,
        onToggleAll = viewModel::toggleAllProjects,
    )
    if (preview.missingKeys.isNotEmpty()) {
        InlineBanner(
            text =
                stringResource(
                    R.string.backup_missing_keys,
                    preview.missingKeys.joinToString(", "),
                ),
            tone = BannerTone.Danger,
        )
    }
    Text(
        text = stringResource(R.string.backup_restore_warning),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    PrimaryButton(
        label = stringResource(R.string.backup_restore_button),
        onClick = onAskConfirm,
        enabled = state.selected.isNotEmpty(),
    )
}

/** The restore is staged. It applies at the next start, and Cancel removes it. */
@Composable
private fun StagedStep(onCancel: () -> Unit) {
    Text(
        text = stringResource(R.string.backup_staged),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
    SecondaryButton(
        label = stringResource(R.string.backup_cancel_restore),
        onClick = onCancel,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** The check stopped. Nothing live changed; the person can pick again. */
@Composable
private fun FailedStep(
    failure: BackupFailure,
    onRetry: () -> Unit,
) {
    InlineBanner(text = backupFailureText(failure), tone = BannerTone.Danger)
    SecondaryButton(
        label = stringResource(R.string.backup_try_again),
        onClick = onRetry,
        modifier = Modifier.fillMaxWidth(),
    )
}
