package app.tether.artifacts

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSearchField
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** Local artifact library and template gallery. Open and mutation callbacks use stable IDs. */
@Composable
fun ArtifactLibraryScreen(
    gateway: ArtifactGateway,
    onBack: () -> Unit,
    onOpenArtifact: (String) -> Unit,
) {
    val model: ArtifactLibraryViewModel =
        viewModel(
            factory = viewModelFactory { initializer { ArtifactLibraryViewModel(gateway) } },
        )
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refresh() }
    var createOpen by remember { mutableStateOf(false) }
    var sortOpen by remember { mutableStateOf(false) }
    var actionId by remember { mutableStateOf<String?>(null) }
    var renameId by remember { mutableStateOf<String?>(null) }
    var deleteId by remember { mutableStateOf<String?>(null) }
    var templatePreview by remember { mutableStateOf<ArtifactTemplate?>(null) }
    val actions =
        LibraryActions(
            onOpen = onOpenArtifact,
            onSort = { sortOpen = true },
            onMore = { actionId = it },
            onPreview = { templatePreview = it },
        )

    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.artifacts_title),
                navigationIcon = { BackButton(onBack) },
            )
        },
        bottomBar = {
            LibraryBottomBar(
                tab = state.tab,
                busy = state.busy,
                onNew = { createOpen = true },
            )
        },
    ) { padding ->
        LibraryColumn(padding, state, model, actions)
    }
    if (createOpen) {
        NewArtifactSheet(
            model = model,
            onDismiss = { createOpen = false },
            onOpenArtifact = onOpenArtifact,
        )
    }
    if (sortOpen) {
        SortSheet(model = model, onDismiss = { sortOpen = false })
    }
    val selected = state.artifacts.firstOrNull { it.id == actionId }
    if (selected != null) {
        ArtifactActionsSheet(
            artifact = selected,
            onDismiss = { actionId = null },
            onRename = {
                renameId = selected.id
                actionId = null
            },
            onDuplicate = {
                actionId = null
                model.duplicate(selected.id, onOpenArtifact)
            },
            onDelete = {
                deleteId = selected.id
                actionId = null
            },
        )
    }
    val toRename = state.artifacts.firstOrNull { it.id == renameId }
    if (toRename != null) {
        RenameSheet(toRename.title, onDismiss = { renameId = null }) { newTitle ->
            model.rename(toRename.id, newTitle)
            renameId = null
        }
    }
    val toDelete = state.artifacts.firstOrNull { it.id == deleteId }
    if (toDelete != null) {
        DeleteArtifactSheet(
            artifact = toDelete,
            onDismiss = { deleteId = null },
            onConfirm = {
                model.delete(toDelete.id)
                deleteId = null
            },
        )
    }
    templatePreview?.let { template ->
        TemplatePreviewSheet(
            template = template,
            busy = state.busy,
            onDismiss = { templatePreview = null },
            onUse = {
                templatePreview = null
                model.createFromTemplate(template.id, onOpenArtifact)
            },
        )
    }
}

/** Callbacks from the library body that open a sheet or an artifact on the screen. */
private class LibraryActions(
    val onOpen: (String) -> Unit,
    val onSort: () -> Unit,
    val onMore: (String) -> Unit,
    val onPreview: (ArtifactTemplate) -> Unit,
)

@Composable
private fun LibraryBottomBar(
    tab: ArtifactLibraryTab,
    busy: Boolean,
    onNew: () -> Unit,
) {
    if (tab == ArtifactLibraryTab.Yours) {
        PrimaryButton(
            label = stringResource(R.string.artifacts_new),
            onClick = onNew,
            modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
            enabled = !busy,
        )
    }
}

@Composable
private fun LibraryColumn(
    padding: PaddingValues,
    state: ArtifactLibraryState,
    model: ArtifactLibraryViewModel,
    actions: LibraryActions,
) {
    Column(
        modifier = Modifier.fillMaxSize().padding(padding),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        LibraryTabs(state.tab, model::setTab)
        TetherSearchField(
            value = state.query,
            onValueChange = model::setQuery,
            placeholder = stringResource(R.string.artifacts_search),
            clearLabel = stringResource(R.string.artifacts_clear_search),
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        KindChips(state.kind, model::setKind)
        if (state.tab == ArtifactLibraryTab.Yours) {
            SortChip(state.sort, actions.onSort)
        }
        if (state.actionFailed) {
            InlineBanner(
                text = stringResource(R.string.artifacts_action_failed),
                tone = BannerTone.Danger,
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
        }
        LibraryListSection(state, model, actions)
    }
}

@Composable
private fun LibraryTabs(
    tab: ArtifactLibraryTab,
    onSelect: (ArtifactLibraryTab) -> Unit,
) {
    val yoursLabel = stringResource(R.string.artifacts_yours)
    val templatesLabel = stringResource(R.string.artifacts_templates)
    SegmentedControl(
        options = ArtifactLibraryTab.entries,
        selected = tab,
        onSelect = onSelect,
        label = { option ->
            if (option == ArtifactLibraryTab.Yours) yoursLabel else templatesLabel
        },
        modifier = Modifier.padding(horizontal = TetherSpace.space4),
    )
}

@Composable
private fun KindChips(
    selected: ArtifactKind?,
    onSelect: (ArtifactKind?) -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = TetherSpace.space4),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        val kinds = listOf<ArtifactKind?>(null) + ArtifactKind.entries
        kinds.forEach { kind ->
            TetherChip(
                label = stringResource(kind?.labelRes() ?: R.string.artifacts_all),
                tone = if (kind == selected) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (kind == selected) TetherIcons.CircleCheck else null,
                onClick = { onSelect(kind) },
            )
        }
    }
}

@Composable
private fun SortChip(
    sort: ArtifactSort,
    onClick: () -> Unit,
) {
    TetherChip(
        label = stringResource(sortLabelRes(sort)),
        trailingChevron = true,
        onClick = onClick,
        modifier = Modifier.padding(horizontal = TetherSpace.space4),
    )
}

@Composable
private fun ColumnScope.LibraryListSection(
    state: ArtifactLibraryState,
    model: ArtifactLibraryViewModel,
    actions: LibraryActions,
) {
    val artifacts =
        remember(state.artifacts, state.sort) {
            sortArtifacts(state.artifacts, state.sort)
        }
    val templates =
        remember(state.templates, state.query, state.kind) {
            filterTemplates(state.templates, state.query, state.kind)
        }
    when {
        state.tab == ArtifactLibraryTab.Templates ->
            TemplateList(
                templates,
                onPreview = actions.onPreview,
                Modifier.weight(1f),
            )
        state.loading ->
            CircularProgressIndicator(
                modifier = Modifier.padding(TetherSpace.space4),
                color = TetherTheme.colors.text3,
            )
        state.failed -> LoadFailed(model::refresh)
        artifacts.isEmpty() -> EmptyLibrary(state.query.isNotBlank())
        else ->
            ArtifactList(
                artifacts,
                onOpen = actions.onOpen,
                onActions = actions.onMore,
                modifier = Modifier.weight(1f),
            )
    }
}

@Composable
internal fun ArtifactKindIcon(kind: ArtifactKind) {
    val icon =
        when (kind) {
            ArtifactKind.Docs -> TetherIcons.FileText
            ArtifactKind.Slides -> TetherIcons.Package
            ArtifactKind.Sheets -> TetherIcons.Folder
            ArtifactKind.Design -> TetherIcons.FilePen
            ArtifactKind.Data -> TetherIcons.ChartColumn
        }
    TetherIcon(icon = icon, contentDescription = null, tint = TetherTheme.colors.text2)
}

internal fun ArtifactKind.labelRes(): Int =
    when (this) {
        ArtifactKind.Docs -> R.string.artifacts_docs
        ArtifactKind.Slides -> R.string.artifacts_slides
        ArtifactKind.Sheets -> R.string.artifacts_sheets
        ArtifactKind.Design -> R.string.artifacts_design
        ArtifactKind.Data -> R.string.artifacts_data
    }

internal fun ArtifactKind.newTitleRes(): Int =
    when (this) {
        ArtifactKind.Docs -> R.string.artifacts_new_docs
        ArtifactKind.Slides -> R.string.artifacts_new_slides
        ArtifactKind.Sheets -> R.string.artifacts_new_sheets
        ArtifactKind.Design -> R.string.artifacts_new_design
        ArtifactKind.Data -> R.string.artifacts_new_data
    }
