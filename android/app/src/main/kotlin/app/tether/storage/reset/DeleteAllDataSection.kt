package app.tether.storage.reset

import android.text.format.Formatter
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace
import app.tether.storage.ConfirmDestructiveSheet

/**
 * The danger zone at the bottom of the Storage screen. One row opens [ConfirmDestructiveSheet].
 * The sheet only calls [onConfirm] once the user has typed the required word. [sizeBytes] is the
 * app's private storage, named in the sheet before the user confirms.
 */
@Composable
fun DeleteAllDataSection(
    state: ResetUiState,
    sizeBytes: Long,
    onConfirm: () -> Unit,
    modifier: Modifier = Modifier,
    onSheetOpened: () -> Unit = {},
    onDeleteFoldersChange: (Boolean) -> Unit = {},
) {
    var sheetOpen by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(state.closing) {
        if (state.closing) sheetOpen = false
    }
    LaunchedEffect(sheetOpen) {
        if (sheetOpen) onSheetOpened()
    }
    Column(modifier = modifier.fillMaxWidth()) {
        SectionTitle(text = stringResource(R.string.storage_reset_section_title))
        ListGroup {
            ListRow(
                title = stringResource(R.string.storage_reset_row_title),
                subtitle = stringResource(R.string.storage_reset_row_subtitle),
                danger = true,
                onClick = { sheetOpen = true },
            )
        }
        Text(
            text = stringResource(R.string.storage_reset_uninstall_note),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
            modifier =
                Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
        )
        if (state.closing) {
            InlineBanner(
                text = stringResource(R.string.storage_reset_closing),
                tone = BannerTone.Info,
            )
        }
    }
    if (sheetOpen) {
        DeleteAllSheet(
            state = state,
            sizeBytes = sizeBytes,
            onConfirm = onConfirm,
            onDeleteFoldersChange = onDeleteFoldersChange,
            onDismiss = { if (!state.busy) sheetOpen = false },
        )
    }
}

/** The confirmation sheet for Delete all app data, with the outside-folder switch when needed. */
@Composable
private fun DeleteAllSheet(
    state: ResetUiState,
    sizeBytes: Long,
    onConfirm: () -> Unit,
    onDeleteFoldersChange: (Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    ConfirmDestructiveSheet(
        title = stringResource(R.string.storage_reset_sheet_title),
        body = stringResource(R.string.storage_reset_sheet_body),
        details =
            listOf(
                stringResource(
                    R.string.storage_reset_detail_size,
                    Formatter.formatShortFileSize(context, sizeBytes),
                ),
                stringResource(R.string.storage_reset_detail_removes),
                stringResource(
                    if (state.deleteFolders) {
                        R.string.storage_reset_detail_keeps_folders
                    } else {
                        R.string.storage_reset_detail_keeps
                    },
                ),
            ),
        confirmLabel = stringResource(R.string.storage_reset_confirm),
        cancelLabel = stringResource(R.string.storage_reset_cancel),
        busy = state.busy,
        failureText = failureText(state),
        onConfirm = onConfirm,
        onDismiss = onDismiss,
        requiredText = stringResource(R.string.storage_reset_required_word),
        extra =
            if (state.folders.isEmpty()) {
                null
            } else {
                { OutsideFoldersChoice(state, onDeleteFoldersChange) }
            },
    )
}

/** The failure line: one text when the reset tried to delete folders too, one when not. */
@Composable
private fun failureText(state: ResetUiState): String? =
    when {
        !state.failed -> null
        state.foldersTried -> stringResource(R.string.storage_reset_failed_folders)
        else -> stringResource(R.string.storage_reset_failed)
    }

/** The switch that widens Delete all to the project folders outside the app. Off by default. */
@Composable
private fun OutsideFoldersChoice(
    state: ResetUiState,
    onChange: (Boolean) -> Unit,
) {
    val context = LocalContext.current
    val folders = state.folders
    val shown = folders.take(SHOWN_FOLDER_NAMES).joinToString(", ") { it.name }
    val names =
        if (folders.size > SHOWN_FOLDER_NAMES) {
            pluralStringResource(
                R.plurals.storage_reset_folders_more,
                folders.size - SHOWN_FOLDER_NAMES,
                shown,
                folders.size - SHOWN_FOLDER_NAMES,
            )
        } else {
            shown
        }
    ListGroup {
        ListRow(
            title =
                pluralStringResource(
                    R.plurals.storage_reset_folders_title,
                    folders.size,
                    folders.size,
                ),
            subtitle =
                stringResource(
                    R.string.storage_reset_folders_subtitle,
                    names,
                    Formatter.formatShortFileSize(context, folders.sumOf(OutsideFolder::bytes)),
                ),
            trailing = {
                Switch(
                    checked = state.deleteFolders,
                    onCheckedChange = onChange,
                    enabled = !state.busy,
                )
            },
        )
    }
}

private const val SHOWN_FOLDER_NAMES = 3
