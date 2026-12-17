package app.tether.nav

import android.content.ClipData
import android.content.ClipboardManager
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
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import app.tether.R
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.viewer.ArtifactViewerScreen
import app.tether.artifacts.viewer.ArtifactViewerViewModel
import app.tether.artifacts.viewer.DefaultArtifactPreviewRenderer
import app.tether.artifacts.viewer.ViewerHandlers
import app.tether.di.AppModule
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The route of the viewer for one agent-made artifact. */
internal const val ARTIFACT_VIEW_ROUTE = "artifacts/view/{artifactId}"

/** The path that opens the viewer for the artifact [id]. */
internal fun artifactViewPath(id: String): String = "artifacts/view/${Uri.encode(id)}"

/**
 * The viewer for the agent-made artifact [id]. It reloads each time the screen resumes, so a
 * version the agent saved while the person was away shows up. Copy puts the shown text on the
 * clipboard, and Export writes the body to a file the person picks.
 */
@Composable
internal fun ArtifactViewerRoute(
    module: AppModule,
    nav: TetherNav,
    id: String,
) {
    val gateway = module.textArtifactGateway
    val model: ArtifactViewerViewModel =
        viewModel(key = "viewer-$id", factory = ArtifactViewerViewModel.factory(gateway, id))
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refresh() }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val failed = stringResource(R.string.artifact_viewer_failed)
    // The artifact on screen when Export was picked, so the file holds the shown version.
    var exporting by remember { mutableStateOf<TextArtifact?>(null) }
    val export =
        rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            val uri = it.data?.data
            val shown = exporting
            exporting = null
            if (uri != null && shown != null) {
                scope.launch {
                    runCatching { writeTextExport(context, shown.text, uri) }
                        .onFailure { module.messages.show(failed) }
                }
            }
        }
    val renderer = remember { DefaultArtifactPreviewRenderer() }
    ArtifactViewerScreen(
        state = state,
        handlers =
            viewerHandlers(
                model = model,
                onCopy = { copyText(context, state.artifact?.text.orEmpty()) },
                onExport = {
                    state.artifact?.let {
                        exporting = it
                        export.launch(exportIntent(it.format, it.title))
                    }
                },
                onOpenSession = { nav.open("session/${Uri.encode(it)}") },
            ),
        renderer = renderer,
        onBack = nav::back,
    )
}

/** The callbacks of the viewer for [model]. Copy, Export, and Open session come from the route. */
private fun viewerHandlers(
    model: ArtifactViewerViewModel,
    onCopy: () -> Unit,
    onExport: () -> Unit,
    onOpenSession: (String) -> Unit,
): ViewerHandlers =
    ViewerHandlers(
        onSelectTab = model::selectTab,
        onEdit = model::startEdit,
        onCancelEdit = model::cancelEdit,
        onSave = model::save,
        onDraftChange = model::onDraftChange,
        onReload = model::reloadAfterConflict,
        onCopy = onCopy,
        onExport = onExport,
        onOpenVersions = model::loadVersions,
        onShowVersion = model::showVersion,
        onOpenSession = onOpenSession,
        onDismissRefused = model::clearRefused,
        onRestore = model::restore,
    )

/** The file extension and MIME type an artifact of [format] exports as. */
internal fun textExportTarget(format: ArtifactFormat): Pair<String, String> =
    when (format) {
        ArtifactFormat.Document, ArtifactFormat.Slides -> "md" to "text/markdown"
        ArtifactFormat.WebPage -> "html" to "text/html"
        ArtifactFormat.Image -> "svg" to "image/svg+xml"
        ArtifactFormat.Code -> "txt" to "text/plain"
        ArtifactFormat.Table -> "csv" to "text/csv"
    }

/** The save-to-file picker for an artifact of [format] named [title]. */
private fun exportIntent(
    format: ArtifactFormat,
    title: String,
): Intent {
    val (extension, mime) = textExportTarget(format)
    return Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType(mime)
        .putExtra(Intent.EXTRA_TITLE, "${title.ifBlank { "artifact" }}.$extension")
}

private suspend fun writeTextExport(
    context: Context,
    text: String,
    uri: Uri,
) {
    val bytes = text.toByteArray(Charsets.UTF_8)
    withContext(Dispatchers.IO) {
        context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            ?: error("Export destination unavailable")
    }
}

private fun copyText(
    context: Context,
    text: String,
) {
    context
        .getSystemService(ClipboardManager::class.java)
        ?.setPrimaryClip(ClipData.newPlainText("artifact", text))
}
