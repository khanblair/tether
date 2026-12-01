package app.tether.storage.machine

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.settings.SettingsPage
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.LinuxStorage

/** Settings > Storage > Linux mode: its parts, the safe removals, and full removal. */
@Composable
fun LinuxStorageScreen(
    viewModel: LinuxStorageViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    SettingsPage(title = stringResource(R.string.storage_machine_linux_title), onBack = onBack) {
        LinuxContent(state = state, onOpen = viewModel::open)
    }
    val sheet = state.sheet
    val usage = state.usage
    if (sheet != null && usage != null) {
        key(sheet) {
            LinuxConfirmSheet(
                sheet = sheet,
                usage = usage,
                state = state,
                onConfirm = viewModel::confirm,
                onDismiss = viewModel::dismiss,
            )
        }
    }
}

/** The banners, then the summary, the parts, and the actions. Waits for the first read. */
@Composable
private fun LinuxContent(
    state: LinuxStorageState,
    onOpen: (LinuxSheet) -> Unit,
) {
    if (state.loadFailed) {
        InlineBanner(
            text = stringResource(R.string.storage_machine_load_failed),
            tone = BannerTone.Danger,
        )
    }
    state.removedBytes?.let { freed ->
        InlineBanner(
            text = stringResource(R.string.storage_machine_removed, formatSize(freed)),
            tone = BannerTone.Success,
        )
    }
    val usage = state.usage ?: return
    val installed = usage.totalBytes > 0L
    ListGroup {
        SizeRow(
            title = stringResource(R.string.storage_machine_linux_title),
            bytes = usage.totalBytes,
            subtitle =
                stringResource(
                    if (installed) {
                        R.string.storage_machine_linux_intro
                    } else {
                        R.string.storage_machine_linux_not_installed
                    },
                ),
        )
    }
    if (installed) {
        LinuxParts(usage)
        LinuxActions(usage, onOpen)
    }
}

/** The four parts of Linux mode with their sizes. */
@Composable
private fun LinuxParts(usage: LinuxStorage) {
    SectionTitle(text = stringResource(R.string.storage_machine_linux_parts_title))
    ListGroup {
        SizeRow(
            title = stringResource(R.string.storage_machine_part_root),
            bytes = usage.rootBytes,
        )
        SizeRow(
            title = stringResource(R.string.storage_machine_part_cache),
            bytes = usage.cacheBytes,
        )
        SizeRow(
            title = stringResource(R.string.storage_machine_part_previous),
            bytes = usage.previousBytes,
        )
        SizeRow(
            title = stringResource(R.string.storage_machine_part_other),
            bytes = usage.otherBytes,
        )
    }
}

/** The removals: the two safe ones when they have something to remove, then full removal last. */
@Composable
private fun LinuxActions(
    usage: LinuxStorage,
    onOpen: (LinuxSheet) -> Unit,
) {
    ListGroup {
        if (usage.cacheBytes > 0L) {
            ListRow(
                title = stringResource(R.string.storage_machine_action_download),
                subtitle = stringResource(R.string.storage_machine_action_download_note),
                onClick = { onOpen(LinuxSheet.RemoveDownload) },
            )
        }
        if (usage.previousBytes > 0L) {
            ListRow(
                title = stringResource(R.string.storage_machine_action_previous),
                subtitle = stringResource(R.string.storage_machine_action_previous_note),
                onClick = { onOpen(LinuxSheet.RemovePrevious) },
            )
        }
        ListRow(
            title = stringResource(R.string.storage_machine_action_remove_all),
            danger = true,
            onClick = { onOpen(LinuxSheet.RemoveAll) },
        )
    }
}

/** One row with a size on the right. A row without [onClick] is for reading only. */
@Composable
internal fun SizeRow(
    title: String,
    bytes: Long,
    subtitle: String? = null,
) {
    ListRow(
        title = title,
        subtitle = subtitle,
        trailing = {
            Text(
                text = formatSize(bytes),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        },
    )
}

/** The confirmation for one removal. Full removal needs the word typed and Linux stopped. */
@Composable
private fun LinuxConfirmSheet(
    sheet: LinuxSheet,
    usage: LinuxStorage,
    state: LinuxStorageState,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val texts = linuxConfirmTexts(sheet, usage)
    val running = sheet == LinuxSheet.RemoveAll && state.linuxRunning
    ConfirmDestructiveSheet(
        title = texts.title,
        body = texts.body,
        details = texts.details,
        confirmLabel = texts.confirm,
        cancelLabel = stringResource(R.string.storage_cancel),
        busy = state.busy,
        confirmBlocked = running,
        failureText =
            if (running) {
                stringResource(R.string.storage_machine_running)
            } else {
                machineFailureText(state.failure)
            },
        onConfirm = onConfirm,
        onDismiss = onDismiss,
        requiredText =
            if (sheet == LinuxSheet.RemoveAll) {
                stringResource(R.string.storage_machine_remove_word)
            } else {
                null
            },
    )
}

@Composable
private fun linuxConfirmTexts(
    sheet: LinuxSheet,
    usage: LinuxStorage,
): MachineConfirmTexts =
    when (sheet) {
        LinuxSheet.RemoveDownload ->
            MachineConfirmTexts(
                title = stringResource(R.string.storage_machine_download_title),
                body = stringResource(R.string.storage_machine_download_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_machine_download_removes,
                            formatSize(usage.cacheBytes),
                        ),
                    ),
                confirm = stringResource(R.string.storage_machine_download_confirm),
            )
        LinuxSheet.RemovePrevious ->
            MachineConfirmTexts(
                title = stringResource(R.string.storage_machine_previous_title),
                body = stringResource(R.string.storage_machine_previous_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_machine_previous_removes,
                            formatSize(usage.previousBytes),
                        ),
                    ),
                confirm = stringResource(R.string.storage_machine_previous_confirm),
            )
        LinuxSheet.RemoveAll ->
            MachineConfirmTexts(
                title = stringResource(R.string.storage_machine_remove_title),
                body = stringResource(R.string.storage_machine_remove_body),
                details =
                    listOf(
                        stringResource(
                            R.string.storage_machine_remove_removes,
                            formatSize(usage.totalBytes),
                        ),
                        stringResource(R.string.storage_machine_remove_stays),
                    ),
                confirm = stringResource(R.string.storage_machine_remove_confirm),
            )
    }
