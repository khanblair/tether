package app.tether.artifacts.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.labelRes
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTextField
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton
import kotlinx.coroutines.delay

/** How long "Copied" stays in the subtitle, in milliseconds. */
private const val COPIED_MILLIS = 2_000L

/**
 * The screen that shows one artifact. The top bar has the title, a small line with the format and
 * version, the Preview and Source icons, and the menu, which holds Reload. While editing, the body
 * is a text field with Save and Cancel, and the field stays above the keyboard.
 */
@Composable
fun ArtifactViewerScreen(
    state: ViewerState,
    handlers: ViewerHandlers,
    renderer: ArtifactPreviewRenderer,
    onBack: () -> Unit,
) {
    var copied by remember { mutableStateOf(false) }
    var versionsOpen by remember { mutableStateOf(false) }
    var reloads by remember { mutableIntStateOf(0) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(COPIED_MILLIS)
            copied = false
        }
    }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = state.artifact?.title.orEmpty(),
                subtitle = state.artifact?.let { viewerSubtitle(it, state, copied) },
                navigationIcon = { BackButton(onBack) },
                actions = {
                    if (state.artifact != null && !state.editing) {
                        ViewerModeActions(selected = state.tab, onSelect = handlers.onSelectTab)
                    }
                    ViewerMenu(
                        state = state,
                        handlers = handlers,
                        onCopy = {
                            copied = true
                            handlers.onCopy()
                        },
                        onVersions = {
                            versionsOpen = true
                            handlers.onOpenVersions()
                        },
                        onReload = {
                            reloads++
                            handlers.onReload()
                        },
                    )
                },
            )
        },
    ) { padding ->
        Column(
            modifier =
                Modifier
                    .padding(padding)
                    .fillMaxSize()
                    .imePadding()
                    .padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            ViewerContent(
                state = state,
                handlers = handlers,
                renderer = renderer,
                reloads = reloads,
            )
        }
    }
    if (versionsOpen) {
        ArtifactVersionsHost(state = state, handlers = handlers, onClose = { versionsOpen = false })
    }
}

/** The body under the top bar: a loading indicator, a failure, or the artifact. */
@Composable
private fun ColumnScope.ViewerContent(
    state: ViewerState,
    handlers: ViewerHandlers,
    renderer: ArtifactPreviewRenderer,
    reloads: Int,
) {
    val artifact = state.artifact
    when {
        artifact == null && state.loading -> LoadingBody()
        artifact == null -> InlineBanner(text = failedText(state), tone = BannerTone.Danger)
        else -> {
            Banners(state = state, handlers = handlers)
            if (state.editing) {
                EditBody(state = state, handlers = handlers)
            } else {
                ReadBody(
                    state = state,
                    handlers = handlers,
                    renderer = renderer,
                    artifact = artifact,
                    reloads = reloads,
                )
            }
        }
    }
}

@Composable
private fun LoadingBody() {
    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator()
    }
}

/** The banners for a conflict, a newer version, a refusal, and a failed call. */
@Composable
private fun Banners(
    state: ViewerState,
    handlers: ViewerHandlers,
) {
    if (state.conflict) {
        InlineBanner(
            text = stringResource(R.string.artifact_viewer_conflict),
            tone = BannerTone.Danger,
            actionLabel = stringResource(R.string.artifact_viewer_reload),
            onAction = handlers.onReload,
        )
    }
    if (state.newVersionAvailable) {
        InlineBanner(
            text = stringResource(R.string.artifact_viewer_new_version),
            tone = BannerTone.Info,
            actionLabel = stringResource(R.string.artifact_viewer_show_it),
            onAction = handlers.onReload,
        )
    }
    state.refused?.let { message ->
        InlineBanner(
            text =
                if (message.isBlank()) {
                    stringResource(R.string.artifact_viewer_refused)
                } else {
                    stringResource(R.string.artifact_viewer_not_saved, message)
                },
            tone = BannerTone.Danger,
            actionLabel = stringResource(R.string.artifact_viewer_dismiss),
            onAction = handlers.onDismissRefused,
        )
    }
    if (state.failed) {
        InlineBanner(text = failedText(state), tone = BannerTone.Danger)
    }
}

/** The text for a failed call. It names what failed when the message can say so. */
@Composable
private fun failedText(state: ViewerState): String =
    when {
        state.artifact == null -> stringResource(R.string.artifact_viewer_load_failed)
        state.editing -> stringResource(R.string.artifact_viewer_save_failed)
        else -> stringResource(R.string.artifact_viewer_failed)
    }

/**
 * The small line under the title: the format, then the version when it is not the first one. An
 * old version shows "v2 of 5". For a moment after Copy it says "Copied" instead.
 */
@Composable
private fun viewerSubtitle(
    artifact: TextArtifact,
    state: ViewerState,
    copied: Boolean,
): String {
    val format = stringResource(artifact.format.labelRes())
    return when {
        copied -> stringResource(R.string.artifact_viewer_copied)
        !state.canEdit ->
            stringResource(
                R.string.artifact_viewer_subtitle_version_of,
                format,
                artifact.version,
                state.latestVersion,
            )
        artifact.version > 1 ->
            stringResource(R.string.artifact_viewer_subtitle_version, format, artifact.version)
        else -> format
    }
}

/**
 * The read-only body: the old-version notice and the Preview or Source content. A change in
 * [reloads] draws the preview from scratch, so a web page runs again.
 */
@Composable
private fun ColumnScope.ReadBody(
    state: ViewerState,
    handlers: ViewerHandlers,
    renderer: ArtifactPreviewRenderer,
    artifact: TextArtifact,
    reloads: Int,
) {
    if (!state.canEdit) {
        InlineBanner(
            text = stringResource(R.string.artifact_viewer_old_version),
            tone = BannerTone.Info,
            actionLabel = stringResource(R.string.artifact_viewer_restore),
            onAction = { handlers.onRestore(artifact.version) },
        )
    }
    if (state.tab == ViewerTab.Preview) {
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            key(reloads) { renderer.Render(artifact) }
        }
    } else {
        SourceText(artifact.text)
    }
}

/** The artifact text in monospace. It scrolls on its own and can be selected. */
@Composable
private fun ColumnScope.SourceText(text: String) {
    Box(
        modifier =
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState()),
    ) {
        SelectionContainer {
            Text(
                text = text,
                style = TetherTheme.mono,
                color = TetherTheme.colors.text,
            )
        }
    }
}

/** The edit field, with Save as the one primary action and Cancel as a text button. */
@Composable
private fun ColumnScope.EditBody(
    state: ViewerState,
    handlers: ViewerHandlers,
) {
    TetherTextField(
        value = state.draft,
        onValueChange = handlers.onDraftChange,
        modifier = Modifier.weight(1f).fillMaxWidth(),
        enabled = !state.saving,
        textStyle = TetherTheme.mono,
        label = { Text(text = stringResource(R.string.artifact_viewer_body_label)) },
    )
    PrimaryButton(
        label = stringResource(R.string.artifact_viewer_save),
        onClick = handlers.onSave,
        modifier = Modifier.fillMaxWidth(),
        enabled = !state.saving,
        loading = state.saving,
    )
    TetherTextButton(
        label = stringResource(R.string.artifact_viewer_cancel),
        onClick = handlers.onCancelEdit,
        enabled = !state.saving,
    )
}
