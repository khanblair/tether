package app.tether.settings

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace
import app.tether.di.LogGateway
import app.tether.messages.AppMessages
import app.tether.storage.ConfirmDestructiveSheet
import app.tether.storage.DeviceSpace
import app.tether.storage.StorageBadge
import app.tether.storage.StorageBar
import app.tether.storage.StorageCategory
import app.tether.storage.StorageLegend
import app.tether.storage.StorageRow
import app.tether.storage.barSegments
import app.tether.storage.reset.DeleteAllDataSection
import app.tether.storage.reset.ResetUiState
import app.tether.storage.storageCategoryName
import app.tether.storage.storageRows
import app.tether.workspace.WorkspaceDataPaths

/** The categories whose row opens a detail screen. Later tasks add their categories here. */
private val CATEGORIES_WITH_DETAIL =
    setOf(
        StorageCategory.Projects,
        StorageCategory.Sessions,
        StorageCategory.MemoryVaultSkills,
        StorageCategory.RewindData,
        StorageCategory.LinuxMode,
        StorageCategory.SandboxPacks,
    )

/**
 * Storage: what Tether keeps on this phone, grouped by who owns it. The cache clear and Delete all
 * app data are the only deletes on this screen, and both ask first. Projects and history are
 * deleted from their own screens.
 */
@Composable
fun DataScreen(
    viewModel: DataViewModel,
    onBack: () -> Unit,
    onOpenWorkspace: () -> Unit,
    onOpenCategory: (StorageCategory) -> Unit,
    onOpenUpdates: () -> Unit,
    resetState: ResetUiState,
    onReset: () -> Unit,
    onResetSheetOpened: () -> Unit,
    onDeleteFoldersChange: (Boolean) -> Unit,
    onOpenBackup: () -> Unit,
    resourceCard: @Composable () -> Unit,
    logGateway: LogGateway?,
    messages: AppMessages,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val unknown = stringResource(R.string.settings_area_size_unknown)
    var confirming by rememberSaveable { mutableStateOf(false) }
    val sizeOf: (Long?) -> String = { bytes ->
        bytes?.let { Formatter.formatShortFileSize(context, it) } ?: unknown
    }
    val usage = state.usage
    SettingsPage(title = stringResource(R.string.settings_area_data_title), onBack = onBack) {
        if (usage != null) {
            SummaryCard(usage = usage, deviceSpace = state.deviceSpace, sizeOf = sizeOf)
            LogsExportSection(source = logGateway, messages = messages)
            AppSection(
                state = state,
                sizeOf = sizeOf,
                onOpenUpdates = onOpenUpdates,
            )
            StorageSections(
                usage = usage,
                paths = state.paths,
                sizeOf = sizeOf,
                onOpenCategory = onOpenCategory,
                onOpenWorkspace = onOpenWorkspace,
                onClearCaches = { confirming = true },
            )
            ListGroup {
                ListRow(
                    title = stringResource(R.string.backup_entry_title),
                    onClick = onOpenBackup,
                )
            }
            resourceCard()
            DeleteAllDataSection(
                state = resetState,
                sizeBytes = usage.appData + usage.linux + usage.runtimes,
                onConfirm = onReset,
                onSheetOpened = onResetSheetOpened,
                onDeleteFoldersChange = onDeleteFoldersChange,
            )
        }
    }
    if (confirming && usage != null) {
        ConfirmDestructiveSheet(
            title = stringResource(R.string.storage_clear_caches_title),
            body =
                stringResource(
                    R.string.storage_clear_caches_body,
                    sizeOf(usage.updateCache + usage.stagingCaches),
                ),
            details =
                listOf(
                    stringResource(R.string.storage_clear_caches_removes),
                    stringResource(R.string.storage_clear_caches_stays),
                ),
            confirmLabel = stringResource(R.string.storage_clear_caches),
            cancelLabel = stringResource(R.string.storage_cancel),
            busy = state.clearing,
            failureText =
                if (state.cacheFailed) stringResource(R.string.storage_clear_failed) else null,
            onConfirm = { viewModel.clearCaches(onDone = { confirming = false }) },
            onDismiss = { confirming = false },
        )
    }
}

/** The total used by Tether, the device's free space, and the bar with its text legend. */
@Composable
private fun SummaryCard(
    usage: StorageUsage,
    deviceSpace: DeviceSpace?,
    sizeOf: (Long?) -> String,
) {
    val segments = remember(usage) { barSegments(storageRows(usage)) }
    ListGroup {
        Column(
            modifier = Modifier.padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.storage_used_by_tether),
                style = MaterialTheme.typography.labelLarge,
                color = TetherTheme.colors.text2,
            )
            Text(
                text = sizeOf(usage.total),
                style = MaterialTheme.typography.headlineMedium,
                color = TetherTheme.colors.text,
            )
            if (deviceSpace != null) {
                Text(
                    text =
                        stringResource(
                            R.string.storage_free_of,
                            sizeOf(deviceSpace.freeBytes),
                            sizeOf(deviceSpace.totalBytes),
                        ),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
            StorageBar(segments = segments)
            StorageLegend(segments = segments)
        }
    }
}

/** The app's own sizes, then the rows for the app's settings and for updates. */
@Composable
private fun AppSection(
    state: DataUiState,
    sizeOf: (Long?) -> String,
    onOpenUpdates: () -> Unit,
) {
    val context = LocalContext.current
    SectionTitle(text = stringResource(R.string.storage_section_app))
    ListGroup {
        ListRow(
            title = stringResource(R.string.storage_app_size),
            trailing = { SizeText(sizeOf(state.appStats?.appBytes)) },
        )
        ListRow(
            title = stringResource(R.string.storage_app_data),
            trailing = { SizeText(sizeOf(state.appStats?.dataBytes)) },
        )
        ListRow(
            title = stringResource(R.string.storage_app_cache),
            trailing = { SizeText(sizeOf(state.appStats?.cacheBytes)) },
        )
        ListRow(
            title = stringResource(R.string.storage_open_app_info),
            onClick = { context.startActivity(appInfoIntent(context.packageName)) },
        )
        ListRow(
            title = stringResource(R.string.storage_check_updates),
            onClick = onOpenUpdates,
        )
    }
}

/** The three groups of categories, the crash report, and the locations list at the bottom. */
@Composable
private fun StorageSections(
    usage: StorageUsage,
    paths: WorkspaceDataPaths?,
    sizeOf: (Long?) -> String,
    onOpenCategory: (StorageCategory) -> Unit,
    onOpenWorkspace: () -> Unit,
    onClearCaches: () -> Unit,
) {
    val rows = storageRows(usage).associateBy { it.category }
    CategorySection(
        title = stringResource(R.string.storage_section_work),
        rows =
            listOfNotNull(
                rows[StorageCategory.Projects],
                rows[StorageCategory.Sessions],
                rows[StorageCategory.MemoryVaultSkills],
            ),
        sizeOf = sizeOf,
        onOpenCategory = onOpenCategory,
    )
    CategorySection(
        title = stringResource(R.string.storage_section_rebuild),
        rows =
            listOfNotNull(
                rows[StorageCategory.LinuxMode],
                rows[StorageCategory.SandboxPacks],
                rows[StorageCategory.Caches],
            ),
        sizeOf = sizeOf,
        onOpenCategory = onOpenCategory,
        extraRows = {
            if (usage.crashReport > 0L) {
                CategoryItem(
                    title = stringResource(R.string.storage_category_crash),
                    meaning = stringResource(R.string.storage_meaning_crash),
                    bytes = usage.crashReport,
                    badge = StorageBadge.Rebuildable,
                    sizeOf = sizeOf,
                    onClick = null,
                )
            }
            ClearCachesRow(onClick = onClearCaches)
        },
    )
    CategorySection(
        title = stringResource(R.string.storage_section_rewind),
        rows = listOfNotNull(rows[StorageCategory.RewindData]),
        sizeOf = sizeOf,
        onOpenCategory = onOpenCategory,
    )
    CategorySection(
        title = stringResource(R.string.storage_section_private),
        rows = listOfNotNull(rows[StorageCategory.Keys]),
        sizeOf = sizeOf,
        onOpenCategory = onOpenCategory,
    )
    if (paths != null) {
        SectionTitle(text = stringResource(R.string.workspace_data_title))
        DataLocations(
            paths = paths,
            usage = usage,
            sizeOf = sizeOf,
            onOpenWorkspace = onOpenWorkspace,
        )
    }
}

/** One titled group of category rows, with optional extra rows at its end. */
@Composable
private fun CategorySection(
    title: String,
    rows: List<StorageRow>,
    sizeOf: (Long?) -> String,
    onOpenCategory: (StorageCategory) -> Unit,
    extraRows: @Composable ColumnScope.() -> Unit = {},
) {
    SectionTitle(text = title)
    ListGroup {
        rows.forEach { row ->
            val clickable = row.category in CATEGORIES_WITH_DETAIL
            CategoryItem(
                title = storageCategoryName(row.category),
                meaning = categoryMeaning(row.category),
                bytes = row.bytes,
                badge = row.badge,
                sizeOf = sizeOf,
                onClick = if (clickable) ({ onOpenCategory(row.category) }) else null,
            )
        }
        extraRows()
    }
}

/** A row with its name, its one-line meaning, its size, and its badge. */
@Composable
private fun CategoryItem(
    title: String,
    meaning: String,
    bytes: Long,
    badge: StorageBadge,
    sizeOf: (Long?) -> String,
    onClick: (() -> Unit)?,
) {
    ListRow(
        title = title,
        subtitle = meaning,
        trailing = { SizeAndBadge(size = sizeOf(bytes), badge = badgeLabel(badge)) },
        onClick = onClick,
    )
}

/** The clear action at the end of the rebuildable group, in its own row. */
@Composable
private fun ClearCachesRow(onClick: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space2),
        horizontalArrangement = Arrangement.End,
    ) {
        SecondaryButton(
            label = stringResource(R.string.storage_clear_caches),
            onClick = onClick,
        )
    }
}
