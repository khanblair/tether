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
import androidx.compose.runtime.saveable.rememberSaveable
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
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSearchField
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.greeting.Suggestion
import app.tether.greeting.SuggestionSaver
import app.tether.session.FirstMessage
import app.tether.shell.BackButton

/**
 * The artifact library. A filter row sits under the search field, the list is below it, and a
 * prompt box at the bottom starts an agent that makes a new artifact in the chosen format. Rows of
 * agent-made artifacts open in the viewer ([onOpenText]); the old editor kinds open in their editor
 * ([onOpenArtifact]).
 */
@Composable
fun ArtifactLibraryScreen(
    gateway: ArtifactGateway,
    onBack: () -> Unit,
    onOpenArtifact: (String) -> Unit,
    onOpenText: (String) -> Unit,
    onStartArtifact: (ArtifactFormat, FirstMessage, () -> Unit) -> Unit,
) {
    val model: ArtifactLibraryViewModel =
        viewModel(
            factory = viewModelFactory { initializer { ArtifactLibraryViewModel(gateway) } },
        )
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refresh() }
    var format by rememberSaveable { mutableStateOf(ArtifactFormat.Document) }
    var suggestion by rememberSaveable(stateSaver = SuggestionSaver) {
        mutableStateOf(Suggestion(""))
    }
    var sortOpen by remember { mutableStateOf(false) }
    var actionId by remember { mutableStateOf<String?>(null) }
    var renameId by remember { mutableStateOf<String?>(null) }
    var deleteId by remember { mutableStateOf<String?>(null) }
    val openArtifact: (String, ArtifactKind) -> Unit = { id, kind ->
        if (kind == ArtifactKind.Text) onOpenText(id) else onOpenArtifact(id)
    }
    val actions =
        LibraryActions(
            onOpen = { artifact -> openArtifact(artifact.id, artifact.kind) },
            onSort = { sortOpen = true },
            onMore = { actionId = it },
            onSuggestion = { suggestion = suggestion.next(it) },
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
            ArtifactPromptBox(
                format = format,
                onFormatChange = { format = it },
                onStart = onStartArtifact,
                suggestion = suggestion,
            )
        },
    ) { padding ->
        LibraryColumn(padding, state, model, actions)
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
                model.duplicate(selected.id) { id -> openArtifact(id, selected.kind) }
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
}

/** Callbacks from the library body that open a sheet or an artifact on the screen. */
private class LibraryActions(
    val onOpen: (ArtifactSummary) -> Unit,
    val onSort: () -> Unit,
    val onMore: (String) -> Unit,
    val onSuggestion: (String) -> Unit,
)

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
        TetherSearchField(
            value = state.query,
            onValueChange = model::setQuery,
            placeholder = stringResource(R.string.artifacts_search),
            clearLabel = stringResource(R.string.artifacts_clear_search),
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        FilterChips(state.filter, model::setFilter)
        SortChip(state.sort, actions.onSort)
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

/** The filter row: All, the five formats, then Editor for the old artifacts. */
@Composable
private fun FilterChips(
    selected: LibraryFilter,
    onSelect: (LibraryFilter) -> Unit,
) {
    val filters =
        listOf<LibraryFilter>(LibraryFilter.All) +
            ArtifactFormat.entries.map { LibraryFilter.Format(it) } +
            LibraryFilter.Editor
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = TetherSpace.space4),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        filters.forEach { filter ->
            val isSelected = filter == selected
            TetherChip(
                label = stringResource(filter.labelRes()),
                tone = if (isSelected) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (isSelected) TetherIcons.CircleCheck else null,
                onClick = { onSelect(filter) },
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
    when {
        state.loading ->
            CircularProgressIndicator(
                modifier = Modifier.padding(TetherSpace.space4),
                color = TetherTheme.colors.text3,
            )
        state.failed -> LoadFailed(model::refresh)
        artifacts.isEmpty() -> EmptyLibrary(state.query.isNotBlank(), actions.onSuggestion)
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
            ArtifactKind.Text -> TetherIcons.FileText
        }
    TetherIcon(icon = icon, contentDescription = null, tint = TetherTheme.colors.text2)
}

private fun LibraryFilter.labelRes(): Int =
    when (this) {
        LibraryFilter.All -> R.string.artifacts_all
        is LibraryFilter.Format -> format.labelRes()
        LibraryFilter.Editor -> R.string.artifact_agent_filter_editor
    }

internal fun ArtifactKind.labelRes(): Int =
    when (this) {
        ArtifactKind.Docs -> R.string.artifacts_docs
        ArtifactKind.Slides -> R.string.artifacts_slides
        ArtifactKind.Sheets -> R.string.artifacts_sheets
        ArtifactKind.Design -> R.string.artifacts_design
        ArtifactKind.Data -> R.string.artifacts_data
        ArtifactKind.Text -> R.string.artifacts_text
    }

internal fun ArtifactKind.newTitleRes(): Int =
    when (this) {
        ArtifactKind.Docs -> R.string.artifacts_new_docs
        ArtifactKind.Slides -> R.string.artifacts_new_slides
        ArtifactKind.Sheets -> R.string.artifacts_new_sheets
        ArtifactKind.Design -> R.string.artifacts_new_design
        ArtifactKind.Data -> R.string.artifacts_new_data
        ArtifactKind.Text -> R.string.artifacts_new_docs
    }
