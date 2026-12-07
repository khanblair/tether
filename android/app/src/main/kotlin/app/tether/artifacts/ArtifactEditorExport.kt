package app.tether.artifacts

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.ListRow
import app.tether.design.components.TetherSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Starts the save-to-file picker. The result writes the export bytes to the chosen URI. */
@Composable
internal fun rememberExportLauncher(
    model: ArtifactEditorViewModel,
    format: ArtifactExportFormat?,
    sheetIndex: Int?,
): ManagedActivityResultLauncher<Intent, ActivityResult> {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    return rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val uri: Uri? = result.data?.data
        if (uri != null && format != null) {
            model.export(format, sheetIndex) { bytes ->
                scope.launch {
                    runCatching { writeExport(context, uri, bytes) }
                        .onFailure { model.markExportFailed() }
                }
            }
        }
    }
}

private suspend fun writeExport(
    context: Context,
    uri: Uri,
    bytes: ByteArray,
) {
    withContext(Dispatchers.IO) {
        context.contentResolver
            .openOutputStream(uri)
            ?.use { it.write(bytes) }
            ?: error("Export destination unavailable")
    }
}

@Composable
internal fun ExportSheet(
    state: ArtifactEditorState,
    onDismiss: () -> Unit,
    onChoose: (ArtifactExportFormat, Int?, String) -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifacts_editor_export), onDismiss = onDismiss) {
        exportOptions(state.record?.kind, state.content).forEach { (format, sheetIndex) ->
            val sheetName = exportSheetName(state.content, sheetIndex)
            ListRow(
                title = sheetName?.let { "${format.name} · $it" } ?: format.name,
                subtitle = format.extension,
                onClick = {
                    onChoose(format, sheetIndex, exportFileName(state.title, sheetName, format))
                },
            )
        }
    }
}

/** Each export format, once per sheet for CSV exports of a sheets artifact. */
private fun exportOptions(
    kind: ArtifactKind?,
    content: ArtifactContent?,
): List<Pair<ArtifactExportFormat, Int?>> =
    exportFormats(kind).flatMap { format ->
        if (format == ArtifactExportFormat.Csv && content is SheetContent) {
            content.sheets.mapIndexed { index, _ -> format to index }
        } else {
            listOf(format to null)
        }
    }

private fun exportSheetName(
    content: ArtifactContent?,
    sheetIndex: Int?,
): String? =
    (content as? SheetContent)
        ?.sheets
        ?.getOrNull(sheetIndex ?: -1)
        ?.name

private fun exportFileName(
    title: String,
    sheetName: String?,
    format: ArtifactExportFormat,
): String {
    val base = title.ifBlank { "artifact" }
    return "$base${sheetName?.let { "-$it" }.orEmpty()}.${format.extension}"
}

internal fun exportIntent(
    format: ArtifactExportFormat,
    fileName: String,
): Intent =
    Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType(format.mimeType)
        .putExtra(Intent.EXTRA_TITLE, fileName)

private fun exportFormats(kind: ArtifactKind?): List<ArtifactExportFormat> =
    when (kind) {
        ArtifactKind.Docs -> listOf(ArtifactExportFormat.Markdown, ArtifactExportFormat.Pdf)
        ArtifactKind.Slides -> listOf(ArtifactExportFormat.Pdf)
        ArtifactKind.Sheets -> listOf(ArtifactExportFormat.Csv, ArtifactExportFormat.Xlsx)
        ArtifactKind.Design -> listOf(ArtifactExportFormat.Svg, ArtifactExportFormat.Png)
        ArtifactKind.Data ->
            listOf(
                ArtifactExportFormat.Csv,
                ArtifactExportFormat.Json,
                ArtifactExportFormat.Png,
            )
        ArtifactKind.Text, null -> emptyList()
    }
