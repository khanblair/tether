package app.tether.artifacts.viewer

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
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
    // The save picker is another screen, and a rotation or a theme change while it is open
    // recreates this one. What is kept is the artifact id, the version, and the file extension,
    // which survive that. The body does not: it can be larger than the saved-state limit, so it
    // is read again when the picker answers.
    var pendingId by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingVersion by rememberSaveable { mutableLongStateOf(0L) }
    var pendingExtension by rememberSaveable { mutableStateOf<String?>(null) }
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            val uri = it.data?.data
            val id = pendingId
            val extension = pendingExtension
            val version = pendingVersion
            pendingId = null
            pendingExtension = null
            if (uri != null && id != null && extension != null) {
                scope.launch {
                    runCatching {
                        writeExport(
                            context,
                            gateway,
                            PendingExport(id, version, extension),
                            uri,
                        )
                    }.onFailure { onFailed() }
                }
            }
        }
    val pick = { artifact: TextArtifact, choice: ExportChoice ->
        pendingId = artifact.id
        pendingVersion = artifact.version
        pendingExtension = choice.extension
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

/** The export the save picker is open for: the artifact, the version shown, and the file type. */
private data class PendingExport(
    val id: String,
    val version: Long,
    val extension: String,
)

private suspend fun writeExport(
    context: Context,
    gateway: TextArtifactGateway,
    job: PendingExport,
    uri: Uri,
) {
    val artifact = gateway.version(job.id, job.version)
    val choice =
        exportChoices(artifact.format).firstOrNull { it.extension == job.extension }
            ?: error("Export type unavailable")
    val bytes = exportBytes(gateway, artifact, choice)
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
