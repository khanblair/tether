package app.tether.storage.reset

import android.text.format.Formatter
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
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
) {
    val context = LocalContext.current
    var sheetOpen by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(state.closing) {
        if (state.closing) sheetOpen = false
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
        if (state.closing) {
            InlineBanner(
                text = stringResource(R.string.storage_reset_closing),
                tone = BannerTone.Info,
            )
        }
    }
    if (sheetOpen) {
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
                    stringResource(R.string.storage_reset_detail_keeps),
                ),
            confirmLabel = stringResource(R.string.storage_reset_confirm),
            cancelLabel = stringResource(R.string.storage_reset_cancel),
            busy = state.busy,
            failureText = if (state.failed) stringResource(R.string.storage_reset_failed) else null,
            onConfirm = onConfirm,
            onDismiss = { if (!state.busy) sheetOpen = false },
            requiredText = stringResource(R.string.storage_reset_required_word),
        )
    }
}
