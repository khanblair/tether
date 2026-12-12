package app.tether.artifacts

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.DangerButton
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** Editor host for all five typed artifacts. The file picker writes Rust export bytes to a URI. */
@Composable
fun ArtifactEditorScreen(
    gateway: ArtifactGateway,
    artifactId: String,
    onBack: () -> Unit,
    onOpenProject: (String) -> Unit,
    onOpenSession: (String) -> Unit,
) {
    val model: ArtifactEditorViewModel =
        viewModel(
            key = "artifact:$artifactId",
            factory =
                viewModelFactory {
                    initializer {
                        ArtifactEditorViewModel(
                            gateway,
                            artifactId,
                        )
                    }
                },
        )
    val state by model.state.collectAsStateWithLifecycle()
    var exportOpen by remember { mutableStateOf(false) }
    var exportFormat by remember { mutableStateOf<ArtifactExportFormat?>(null) }
    var exportSheetIndex by remember { mutableStateOf<Int?>(null) }
    var leaveOpen by remember { mutableStateOf(false) }
    val launcher = rememberExportLauncher(model, exportFormat, exportSheetIndex)
    val requestBack = {
        if (state.dirty) leaveOpen = true else onBack()
    }
    BackHandler(enabled = state.dirty) { requestBack() }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            EditorTopBar(
                state = state,
                onBack = requestBack,
                onExport = { exportOpen = true },
            )
        },
        bottomBar = { EditorBottomBar(state = state, onSave = { model.save() }) },
    ) { padding ->
        EditorBody(
            padding = padding,
            state = state,
            model = model,
            deps = EditorDeps(gateway, artifactId, onOpenProject, onOpenSession),
        )
    }
    if (exportOpen) {
        ExportSheet(
            state = state,
            onDismiss = { exportOpen = false },
            onChoose = { format, sheetIndex, fileName ->
                exportOpen = false
                exportFormat = format
                exportSheetIndex = sheetIndex
                model.save {
                    launcher.launch(exportIntent(format, fileName))
                }
            },
        )
    }
    if (leaveOpen) {
        LeaveSheet(
            onCancel = { leaveOpen = false },
            onDiscard = {
                leaveOpen = false
                onBack()
            },
        )
    }
}

@Composable
private fun EditorTopBar(
    state: ArtifactEditorState,
    onBack: () -> Unit,
    onExport: () -> Unit,
) {
    TetherTopBar(
        title = state.title.ifBlank { stringResource(R.string.artifacts_title) },
        subtitle = state.record?.kind?.let { stringResource(it.labelRes()) },
        navigationIcon = { BackButton(onBack) },
        actions = {
            TetherTextButton(
                label = stringResource(R.string.artifacts_editor_export),
                onClick = onExport,
                enabled = state.record != null && !state.saving && !state.dirty,
            )
        },
    )
}

@Composable
private fun EditorBottomBar(
    state: ArtifactEditorState,
    onSave: () -> Unit,
) {
    if (state.record != null) {
        if (state.dirty) {
            PrimaryButton(
                label = stringResource(R.string.artifacts_editor_save),
                onClick = onSave,
                enabled = state.title.isNotBlank(),
                loading = state.saving,
                modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
            )
        } else {
            Text(
                text = stringResource(R.string.artifacts_editor_saved),
                style = MaterialTheme.typography.labelSmall,
                color = TetherTheme.colors.text3,
                modifier = Modifier.padding(TetherSpace.space4),
            )
        }
    }
}

/** What the editor body needs besides its state: the gateway, the id and the link callbacks. */
private class EditorDeps(
    val gateway: ArtifactGateway,
    val artifactId: String,
    val onOpenProject: (String) -> Unit,
    val onOpenSession: (String) -> Unit,
)

@Composable
private fun EditorBody(
    padding: PaddingValues,
    state: ArtifactEditorState,
    model: ArtifactEditorViewModel,
    deps: EditorDeps,
) {
    when {
        state.loading -> EditorLoading(padding)
        state.failed -> EditorFailed(padding, onRetry = model::reload)
        else -> {
            if (state.content != null) {
                EditorColumn(padding, state, model, deps)
            }
        }
    }
}

@Composable
private fun EditorLoading(padding: PaddingValues) {
    CircularProgressIndicator(
        modifier = Modifier.padding(padding).padding(TetherSpace.space4),
        color = TetherTheme.colors.text3,
    )
}

@Composable
private fun EditorFailed(
    padding: PaddingValues,
    onRetry: () -> Unit,
) {
    Column(Modifier.padding(padding).padding(TetherSpace.space4)) {
        InlineBanner(
            text = stringResource(R.string.artifacts_load_failed),
            tone = BannerTone.Danger,
        )
        SecondaryButton(
            label = stringResource(R.string.artifacts_try_again),
            onClick = onRetry,
        )
    }
}

@Composable
private fun EditorColumn(
    padding: PaddingValues,
    state: ArtifactEditorState,
    model: ArtifactEditorViewModel,
    deps: EditorDeps,
) {
    val content = state.content ?: return
    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .padding(
                    padding,
                ).verticalScroll(rememberScrollState())
                .padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space4),
    ) {
        EditorBanners(state)
        ArtifactTextField(
            value = state.title,
            onValueChange = model::setTitle,
            label = stringResource(R.string.artifacts_editor_title),
            modifier = Modifier.fillMaxWidth(),
            isError = state.title.isBlank(),
        )
        UndoRedoRow(state, model)
        EditorSection(content, state, model, deps)
        EditorSourceRows(state.record, deps.onOpenProject, deps.onOpenSession)
    }
}

@Composable
private fun EditorBanners(state: ArtifactEditorState) {
    if (state.saveFailed) {
        val saveText =
            if (state.conflict) {
                R.string.artifacts_editor_conflict
            } else {
                R.string.artifacts_action_failed
            }
        InlineBanner(
            text = stringResource(saveText),
            tone = BannerTone.Danger,
        )
    }
    if (state.exportFailed) {
        InlineBanner(
            text = stringResource(R.string.artifacts_editor_export_failed),
            tone = BannerTone.Danger,
        )
    }
}

@Composable
private fun UndoRedoRow(
    state: ArtifactEditorState,
    model: ArtifactEditorViewModel,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_undo),
            onClick = model::undo,
            enabled = state.undo.isNotEmpty(),
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_redo),
            onClick = model::redo,
            enabled = state.redo.isNotEmpty(),
        )
    }
}

@Composable
private fun EditorSection(
    content: ArtifactContent,
    state: ArtifactEditorState,
    model: ArtifactEditorViewModel,
    deps: EditorDeps,
) {
    when (content) {
        is DocContent ->
            DocsEditor(
                content,
                state.readMode,
                model::edit,
                model::setReadMode,
            )
        is SlideContent ->
            SlidesEditor(
                content,
                state.readMode,
                model::edit,
                model::setReadMode,
            )
        is SheetContent ->
            SheetsEditor(
                content,
                deps.artifactId,
                state.record?.revision ?: 0L,
                state.dirty,
                deps.gateway,
                model::edit,
            )
        is DesignContent -> DesignEditor(content, model::edit)
        is DataContent ->
            DataEditor(
                content,
                deps.artifactId,
                state.record?.revision ?: 0L,
                state.dirty,
                deps.gateway,
                model::edit,
            )
    }
}

@Composable
private fun EditorSourceRows(
    record: ArtifactRecord?,
    onOpenProject: (String) -> Unit,
    onOpenSession: (String) -> Unit,
) {
    record?.sourceProjectId?.let { projectId ->
        ListRow(
            title = stringResource(R.string.artifacts_editor_source_project),
            subtitle = projectId,
            onClick = { onOpenProject(projectId) },
        )
    }
    record?.sourceSessionId?.let { sessionId ->
        ListRow(
            title = stringResource(R.string.artifacts_editor_source_session),
            subtitle = sessionId,
            onClick = { onOpenSession(sessionId) },
        )
    }
}

@Composable
private fun LeaveSheet(
    onCancel: () -> Unit,
    onDiscard: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifacts_editor_unsaved), onDismiss = onCancel) {
        Text(
            text = stringResource(R.string.artifacts_editor_leave_body),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        Row(modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4)) {
            TetherTextButton(
                label = stringResource(R.string.artifacts_cancel),
                onClick = onCancel,
            )
            Spacer(Modifier.weight(1f))
            DangerButton(
                label = stringResource(R.string.artifacts_editor_discard),
                onClick = onDiscard,
                filled = true,
            )
        }
    }
}
