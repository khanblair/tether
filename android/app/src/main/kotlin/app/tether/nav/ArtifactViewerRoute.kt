package app.tether.nav

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import app.tether.R
import app.tether.artifacts.viewer.ArtifactViewerScreen
import app.tether.artifacts.viewer.ArtifactViewerViewModel
import app.tether.artifacts.viewer.DefaultArtifactPreviewRenderer
import app.tether.artifacts.viewer.ViewerHandlers
import app.tether.artifacts.viewer.rememberViewerExport
import app.tether.di.AppModule

/** The route of the viewer for one agent-made artifact. */
internal const val ARTIFACT_VIEW_ROUTE = "artifacts/view/{artifactId}"

/** The path that opens the viewer for the artifact [id]. */
internal fun artifactViewPath(id: String): String = "artifacts/view/${Uri.encode(id)}"

/**
 * The viewer for the agent-made artifact [id]. It reloads each time the screen resumes, so a
 * version the agent saved while the person was away shows up. Copy puts the shown text on the
 * clipboard, and Export saves the artifact as a file the person picks.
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
    val failed = stringResource(R.string.artifact_viewer_failed)
    val export = rememberViewerExport(gateway) { module.messages.show(failed) }
    val renderer = remember { DefaultArtifactPreviewRenderer() }
    ArtifactViewerScreen(
        state = state,
        handlers =
            viewerHandlers(
                model = model,
                onCopy = { copyText(context, state.artifact?.text.orEmpty()) },
                onExport = { state.artifact?.let(export) },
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

private fun copyText(
    context: Context,
    text: String,
) {
    context
        .getSystemService(ClipboardManager::class.java)
        ?.setPrimaryClip(ClipData.newPlainText("artifact", text))
}
