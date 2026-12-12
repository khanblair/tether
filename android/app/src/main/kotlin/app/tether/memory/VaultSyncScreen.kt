package app.tether.memory

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.DangerButton
import app.tether.design.components.DashboardCard
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** The zip types the Import picker accepts. */
private val ZIP_MIME_TYPES = arrayOf("application/zip", "application/x-zip-compressed")

/** The MIME type of the Export save dialog. */
private const val ZIP_MIME_TYPE = "application/zip"

/**
 * The export and sync destination. It creates the gateway and the view model, and it turns each
 * picker result into a view model call. A cancelled picker (null) does nothing.
 */
@Composable
fun VaultSyncRoute(onBack: () -> Unit) {
    val context = LocalContext.current
    val gateway = remember { createVaultSyncGateway(context) }
    val viewModel: VaultSyncViewModel =
        viewModel(factory = viewModelFactory { initializer { VaultSyncViewModel(gateway) } })
    val exportName = stringResource(R.string.vault_sync_export_file_name)
    val exportPicker =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(ZIP_MIME_TYPE)) {
            it?.let { uri -> viewModel.exportTo(uri.toVaultUri()) }
        }
    val importPicker =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) {
            it?.let { uri -> viewModel.importFrom(uri.toVaultUri()) }
        }
    val folderPicker =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) {
            it?.let { uri -> viewModel.chooseFolder(uri.toVaultUri()) }
        }
    VaultSyncScreen(
        viewModel = viewModel,
        onBack = onBack,
        onPickExport = { exportPicker.launch(exportName) },
        onPickImport = { importPicker.launch(ZIP_MIME_TYPES) },
        onPickFolder = { folderPicker.launch(null) },
    )
}

/** The export and sync screen: three sections, each with one explanation and its buttons. */
@Composable
fun VaultSyncScreen(
    viewModel: VaultSyncViewModel,
    onBack: () -> Unit,
    onPickExport: () -> Unit,
    onPickImport: () -> Unit,
    onPickFolder: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.vault_sync_title),
                navigationIcon = { BackButton(onBack) },
            )
        },
    ) { padding ->
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .padding(padding)
                    .verticalScroll(rememberScrollState())
                    .padding(TetherSpace.space4),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                modifier = Modifier.widthIn(max = TetherSize.transcriptMax).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                ExportSection(state = state, onPickExport = onPickExport)
                ImportSection(state = state, onPickImport = onPickImport)
                FolderSection(
                    state = state,
                    onPickFolder = onPickFolder,
                    onSyncNow = viewModel::syncNow,
                    onStop = viewModel::stopSyncing,
                )
            }
        }
    }
}

@Composable
private fun ExportSection(
    state: VaultSyncUiState,
    onPickExport: () -> Unit,
) {
    SyncCard(
        title = stringResource(R.string.vault_sync_export_title),
        body = stringResource(R.string.vault_sync_export_body),
        working = state.working == VaultSyncAction.Export,
        report = state.reports[VaultSyncAction.Export],
    ) {
        SecondaryButton(
            label = stringResource(R.string.vault_sync_export_button),
            onClick = onPickExport,
            modifier = Modifier.fillMaxWidth(),
            enabled = state.working == null,
        )
    }
}

@Composable
private fun ImportSection(
    state: VaultSyncUiState,
    onPickImport: () -> Unit,
) {
    SyncCard(
        title = stringResource(R.string.vault_sync_import_title),
        body = stringResource(R.string.vault_sync_import_body),
        working = state.working == VaultSyncAction.Import,
        report = state.reports[VaultSyncAction.Import],
    ) {
        SecondaryButton(
            label = stringResource(R.string.vault_sync_import_button),
            onClick = onPickImport,
            modifier = Modifier.fillMaxWidth(),
            enabled = state.working == null,
        )
    }
}

@Composable
private fun FolderSection(
    state: VaultSyncUiState,
    onPickFolder: () -> Unit,
    onSyncNow: () -> Unit,
    onStop: () -> Unit,
) {
    val idle = state.working == null
    val folder = state.folder
    SyncCard(
        title = stringResource(R.string.vault_sync_folder_title),
        body = stringResource(R.string.vault_sync_folder_body),
        working = state.working == VaultSyncAction.Sync || state.working == VaultSyncAction.Folder,
        report = state.reports[VaultSyncAction.Sync],
        lead = { FolderName(folder = folder, name = state.folderName) },
    ) {
        if (folder == null) {
            PrimaryButton(
                label = stringResource(R.string.vault_sync_folder_choose),
                onClick = onPickFolder,
                enabled = idle,
                loading = state.working == VaultSyncAction.Folder,
            )
        } else {
            PrimaryButton(
                label = stringResource(R.string.vault_sync_folder_sync),
                onClick = onSyncNow,
                enabled = idle,
                loading = state.working == VaultSyncAction.Sync,
            )
            SecondaryButton(
                label = stringResource(R.string.vault_sync_folder_choose),
                onClick = onPickFolder,
                modifier = Modifier.fillMaxWidth(),
                enabled = idle,
            )
            DangerButton(
                label = stringResource(R.string.vault_sync_folder_stop),
                onClick = onStop,
                modifier = Modifier.fillMaxWidth(),
                enabled = idle,
            )
        }
    }
}

@Composable
private fun FolderName(
    folder: VaultUri?,
    name: String?,
) {
    val text =
        when {
            folder == null -> stringResource(R.string.vault_sync_folder_none)
            name.isNullOrBlank() -> stringResource(R.string.vault_sync_folder_unnamed)
            else -> name
        }
    Text(
        text = text,
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
}

/**
 * One section card: a title, one explanation line, an optional [lead] line, the [buttons], a
 * progress bar while [working], and the result of the last action.
 */
@Composable
private fun SyncCard(
    title: String,
    body: String,
    working: Boolean,
    report: VaultSyncReport?,
    lead: (@Composable () -> Unit)? = null,
    buttons: @Composable () -> Unit,
) {
    DashboardCard(title = title) {
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        lead?.invoke()
        Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
            buttons()
        }
        if (working) {
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
        }
        report?.let { ReportBlock(it) }
    }
}

/** The result line, then the conflict and rejected paths. A failure shows as a danger banner. */
@Composable
private fun ReportBlock(report: VaultSyncReport) {
    val headline = report.headline
    if (headline is VaultSyncHeadline.Failed) {
        InlineBanner(
            text = stringResource(headline.problem.messageRes()),
            tone = BannerTone.Danger,
        )
    } else {
        Text(
            text = headlineText(headline),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
    if (report.conflictPaths.isNotEmpty()) {
        PathList(
            heading = stringResource(R.string.vault_sync_conflicts_heading),
            paths = report.conflictPaths,
        )
    }
    if (report.rejectedPaths.isNotEmpty()) {
        PathList(
            heading = stringResource(R.string.vault_sync_rejected_heading),
            paths = report.rejectedPaths,
        )
    }
}

@Composable
private fun headlineText(headline: VaultSyncHeadline): String =
    when (headline) {
        VaultSyncHeadline.Exported -> stringResource(R.string.vault_sync_exported)
        is VaultSyncHeadline.Imported ->
            stringResource(
                R.string.vault_sync_imported,
                noteCount(headline.imported),
                headline.skipped,
                conflictCount(headline.conflicts),
            )
        is VaultSyncHeadline.Synced ->
            stringResource(
                R.string.vault_sync_synced,
                noteCount(headline.toPhone),
                headline.toFolder,
                conflictCount(headline.conflicts),
            )
        is VaultSyncHeadline.Failed -> stringResource(headline.problem.messageRes())
    }

@Composable
private fun noteCount(count: Int): String =
    pluralStringResource(R.plurals.vault_sync_note_count, count, count)

@Composable
private fun conflictCount(count: Int): String =
    pluralStringResource(R.plurals.vault_sync_conflict_count, count, count)

/** A heading, then one path per line. */
@Composable
private fun PathList(
    heading: String,
    paths: List<String>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        Text(
            text = heading,
            style = MaterialTheme.typography.labelLarge,
            color = TetherTheme.colors.text2,
            modifier = Modifier.semantics { heading() },
        )
        paths.forEach { path ->
            Text(
                text = path,
                style = TetherTheme.monoSmall,
                color = TetherTheme.colors.text2,
            )
        }
    }
}

/** The sentence that explains [this] problem. */
@StringRes
private fun VaultSyncProblem.messageRes(): Int =
    when (this) {
        VaultSyncProblem.Unavailable -> R.string.vault_sync_problem_unavailable
        VaultSyncProblem.InvalidArchive -> R.string.vault_sync_problem_invalid_archive
        VaultSyncProblem.VaultNotEmpty -> R.string.vault_sync_problem_vault_not_empty
        VaultSyncProblem.FolderUnavailable -> R.string.vault_sync_problem_folder
        VaultSyncProblem.Cancelled -> R.string.vault_sync_problem_cancelled
    }
