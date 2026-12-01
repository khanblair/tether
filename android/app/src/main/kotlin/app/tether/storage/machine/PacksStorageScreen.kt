package app.tether.storage.machine

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.PackStorage

/** Settings > Storage > Sandbox packs: each version, with removal of one or of the old. */
@Composable
fun PacksStorageScreen(
    viewModel: PacksStorageViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    SettingsPage(title = stringResource(R.string.storage_machine_packs_title), onBack = onBack) {
        PacksContent(state = state, onRemove = viewModel::askRemove, onPrune = viewModel::askPrune)
    }
    val sheet = state.sheet
    if (sheet != null) {
        key(sheet) {
            PackConfirmSheet(
                sheet = sheet,
                state = state,
                onConfirm = viewModel::confirm,
                onDismiss = viewModel::dismiss,
            )
        }
    }
}

/** The intro, the banners, then the pack rows, an empty line, and the prune action. */
@Composable
private fun PacksContent(
    state: PacksStorageState,
    onRemove: (PackStorage) -> Unit,
    onPrune: () -> Unit,
) {
    Text(
        text = stringResource(R.string.storage_machine_packs_intro),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
        modifier = Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
    )
    if (state.loadFailed) {
        InlineBanner(
            text = stringResource(R.string.storage_machine_packs_load_failed),
            tone = BannerTone.Danger,
        )
    }
    state.removedBytes?.let { freed ->
        InlineBanner(
            text = stringResource(R.string.storage_machine_removed, formatSize(freed)),
            tone = BannerTone.Success,
        )
    }
    val packs = state.packs ?: return
    if (packs.isEmpty()) {
        Text(
            text = stringResource(R.string.storage_machine_packs_empty),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        return
    }
    ListGroup {
        packs.forEach { pack -> PackRow(pack = pack, onRemove = { onRemove(pack) }) }
    }
    if (hasOldVersions(packs)) {
        ListGroup {
            ListRow(
                title = stringResource(R.string.storage_machine_prune),
                danger = true,
                onClick = onPrune,
            )
        }
    }
}

/** One installed pack version: its name, its size, and a Remove action. */
@Composable
private fun PackRow(
    pack: PackStorage,
    onRemove: () -> Unit,
) {
    ListRow(
        title = stringResource(R.string.storage_machine_pack_title, pack.id, pack.version),
        trailing = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = formatSize(pack.bytes),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
                Spacer(Modifier.width(TetherSpace.space2))
                TetherTextButton(
                    label = stringResource(R.string.storage_machine_pack_remove),
                    onClick = onRemove,
                    tone = TextButtonTone.Danger,
                )
            }
        },
    )
}

/** The confirmation for one removal, or for pruning the old versions. Neither needs typing. */
@Composable
private fun PackConfirmSheet(
    sheet: PackSheet,
    state: PacksStorageState,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val texts = packConfirmTexts(sheet)
    ConfirmDestructiveSheet(
        title = texts.title,
        body = texts.body,
        details = texts.details,
        confirmLabel = texts.confirm,
        cancelLabel = stringResource(R.string.storage_cancel),
        busy = state.busy,
        failureText = machineFailureText(state.failure),
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}

@Composable
private fun packConfirmTexts(sheet: PackSheet): MachineConfirmTexts =
    when (sheet) {
        is PackSheet.Remove ->
            MachineConfirmTexts(
                title =
                    stringResource(
                        R.string.storage_machine_pack_remove_title,
                        sheet.pack.id,
                        sheet.pack.version,
                    ),
                body = stringResource(R.string.storage_machine_pack_remove_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_machine_pack_remove_removes,
                            sheet.pack.id,
                            sheet.pack.version,
                            formatSize(sheet.pack.bytes),
                        ),
                        stringResource(R.string.storage_machine_pack_remove_stays),
                    ),
                confirm = stringResource(R.string.storage_machine_pack_remove_confirm),
            )
        PackSheet.Prune ->
            MachineConfirmTexts(
                title = stringResource(R.string.storage_machine_prune_title),
                body = stringResource(R.string.storage_machine_prune_body),
                details = emptyList(),
                confirm = stringResource(R.string.storage_machine_prune_confirm),
            )
    }
