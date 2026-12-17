package app.tether.artifacts.viewer

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.TextArtifactGateway
import app.tether.design.components.ListRow
import app.tether.design.components.TetherSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The artifact on screen and the file type picked for it, kept until the picker answers. */
private data class PendingExport(
    val artifact: TextArtifact,
    val choice: ExportChoice,
)

/**
 * The Export action of the viewer. The returned function starts it for the artifact on screen: a
 * format with one file type opens the save picker at once, and one with several opens a sheet
 * first. The file holds the version that was shown, not a newer one. [onFailed] runs when the
 * file cannot be made or written.
 */
@Composable
internal fun rememberViewerExport(
    gateway: TextArtifactGateway,
    onFailed: () -> Unit,
): (TextArtifact) -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var choosing by remember { mutableStateOf<TextArtifact?>(null) }
    var pending by remember { mutableStateOf<PendingExport?>(null) }
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            val uri = it.data?.data
            val job = pending
            pending = null
            if (uri != null && job != null) {
                scope.launch {
                    runCatching { writeExport(context, gateway, job, uri) }.onFailure { onFailed() }
                }
            }
        }
    val pick = { artifact: TextArtifact, choice: ExportChoice ->
        pending = PendingExport(artifact, choice)
        picker.launch(saveIntent(artifact.title, choice))
    }
    choosing?.let { artifact ->
        ViewerExportSheet(
            choices = exportChoices(artifact.format),
            onDismiss = { choosing = null },
            onChoose = { choice ->
                choosing = null
                pick(artifact, choice)
            },
        )
    }
    return { artifact ->
        val choices = exportChoices(artifact.format)
        if (choices.size == 1) pick(artifact, choices.first()) else choosing = artifact
    }
}

/** The sheet that lists the file types of an artifact. */
@Composable
private fun ViewerExportSheet(
    choices: List<ExportChoice>,
    onDismiss: () -> Unit,
    onChoose: (ExportChoice) -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifact_viewer_export), onDismiss = onDismiss) {
        choices.forEach { choice ->
            ListRow(
                title = stringResource(choice.label),
                subtitle = ".${choice.extension}",
                onClick = { onChoose(choice) },
            )
        }
    }
}

private fun saveIntent(
    title: String,
    choice: ExportChoice,
): Intent =
    Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType(choice.mime)
        .putExtra(Intent.EXTRA_TITLE, exportFileName(title, choice.extension))

private suspend fun writeExport(
    context: Context,
    gateway: TextArtifactGateway,
    job: PendingExport,
    uri: Uri,
) {
    val bytes = exportBytes(gateway, job.artifact, job.choice)
    withContext(Dispatchers.IO) {
        context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            ?: error("Export destination unavailable")
    }
}

/**
 * The bytes of [artifact] as [choice]. The text types are the body as it is, the Office types come
 * from the core, and the PDF is drawn here. All three use the text that was shown.
 */
internal suspend fun exportBytes(
    gateway: TextArtifactGateway,
    artifact: TextArtifact,
    choice: ExportChoice,
): ByteArray =
    when (choice.kind) {
        ExportKind.TEXT -> artifact.text.toByteArray(Charsets.UTF_8)
        ExportKind.CORE ->
            gateway.exportBody(artifact.title, artifact.format, artifact.text, choice.extension)
        ExportKind.PDF ->
            withContext(Dispatchers.Default) { PdfExport.render(artifact.format, artifact.text) }
    }
