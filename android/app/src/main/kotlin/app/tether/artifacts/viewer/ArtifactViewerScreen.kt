package app.tether.artifacts.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.TextArtifact
import app.tether.design.EllipsisVertical
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherPopoverItem
import app.tether.design.components.TetherPopoverMenu
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTextField
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/**
 * The screen that shows one artifact: its title, a menu, the format and version, the banners, and
 * the Preview and Source tabs. While editing, the Source tab becomes a text field with Save and
 * Cancel. The field stays above the keyboard.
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
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = state.artifact?.title.orEmpty(),
                navigationIcon = { BackButton(onBack) },
                actions = {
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
            ViewerContent(state = state, handlers = handlers, renderer = renderer, copied = copied)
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
    copied: Boolean,
) {
    val artifact = state.artifact
    when {
        artifact == null && state.loading -> LoadingBody()
        artifact == null -> InlineBanner(text = failedText(state), tone = BannerTone.Danger)
        else -> {
            Banners(state = state, handlers = handlers)
            InfoRow(artifact = artifact, state = state, copied = copied)
            if (state.editing) {
                EditBody(state = state, handlers = handlers)
            } else {
                ReadBody(
                    state = state,
                    handlers = handlers,
                    renderer = renderer,
                    artifact = artifact,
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

/** The format as a neutral chip, then "Version N", or "Version N of M" for an old version. */
@Composable
private fun InfoRow(
    artifact: TextArtifact,
    state: ViewerState,
    copied: Boolean,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        TetherChip(label = stringResource(formatLabel(artifact.format)), tone = ChipTone.Neutral)
        val versionText =
            if (state.canEdit) {
                stringResource(R.string.artifact_viewer_version, artifact.version)
            } else {
                stringResource(
                    R.string.artifact_viewer_version_of,
                    artifact.version,
                    state.latestVersion,
                )
            }
        Text(
            text = versionText,
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text2,
        )
        if (copied) {
            Text(
                text = stringResource(R.string.artifact_viewer_copied),
                style = MaterialTheme.typography.labelMedium,
                color = TetherTheme.colors.text2,
            )
        }
    }
}

/** The read-only body: the old-version notice, the tabs, and the Preview or Source content. */
@Composable
private fun ColumnScope.ReadBody(
    state: ViewerState,
    handlers: ViewerHandlers,
    renderer: ArtifactPreviewRenderer,
    artifact: TextArtifact,
) {
    if (!state.canEdit) {
        InlineBanner(
            text = stringResource(R.string.artifact_viewer_old_version),
            tone = BannerTone.Info,
            actionLabel = stringResource(R.string.artifact_viewer_restore),
            onAction = { handlers.onRestore(artifact.version) },
        )
    }
    ViewerTabs(selected = state.tab, onSelect = handlers.onSelectTab)
    if (state.tab == ViewerTab.Preview) {
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            renderer.Render(artifact)
        }
    } else {
        SourceText(artifact.text)
    }
}

@Composable
private fun ViewerTabs(
    selected: ViewerTab,
    onSelect: (ViewerTab) -> Unit,
) {
    val previewLabel = stringResource(R.string.artifact_viewer_tab_preview)
    val sourceLabel = stringResource(R.string.artifact_viewer_tab_source)
    SegmentedControl(
        options = ViewerTab.entries,
        selected = selected,
        onSelect = onSelect,
        label = { tab -> if (tab == ViewerTab.Preview) previewLabel else sourceLabel },
    )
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

/**
 * The three-dots menu. Copy, Export, and Versions are always there. Edit shows only on the newest
 * version and not while editing. Open session shows only when the artifact has a session.
 */
@Composable
private fun RowScope.ViewerMenu(
    state: ViewerState,
    handlers: ViewerHandlers,
    onCopy: () -> Unit,
    onVersions: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }

    fun choose(action: () -> Unit) {
        menuOpen = false
        action()
    }
    Box {
        TetherIconButton(
            icon = TetherIcons.EllipsisVertical,
            contentDescription = stringResource(R.string.artifact_viewer_menu_description),
            onClick = { menuOpen = true },
        )
        TetherPopoverMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_copy),
                onClick = { choose(onCopy) },
            )
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_export),
                onClick = { choose(handlers.onExport) },
            )
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_versions),
                onClick = { choose(onVersions) },
            )
            if (state.canEdit && !state.editing) {
                TetherPopoverItem(
                    label = stringResource(R.string.artifact_viewer_edit),
                    onClick = { choose(handlers.onEdit) },
                )
            }
            val session = state.artifact?.sourceSessionId
            if (session != null) {
                TetherPopoverItem(
                    label = stringResource(R.string.artifact_viewer_open_session),
                    onClick = { choose { handlers.onOpenSession(session) } },
                )
            }
        }
    }
}

/** The label resource for each format. */
private fun formatLabel(format: ArtifactFormat): Int =
    when (format) {
        ArtifactFormat.Document -> R.string.artifact_viewer_format_document
        ArtifactFormat.WebPage -> R.string.artifact_viewer_format_web_page
        ArtifactFormat.Image -> R.string.artifact_viewer_format_image
        ArtifactFormat.Code -> R.string.artifact_viewer_format_code
        ArtifactFormat.Table -> R.string.artifact_viewer_format_table
    }
