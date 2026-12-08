package app.tether.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.Archive
import app.tether.design.ListFilter
import app.tether.design.Pin
import app.tether.design.PinOff
import app.tether.design.RefreshCw
import app.tether.design.SquarePen
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.AttentionIconButton
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.SectionTitle
import app.tether.design.components.SelectionTopBar
import app.tether.design.components.TetherCreateButton
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherLargeTitleBar
import app.tether.design.components.TetherPopoverItem
import app.tether.design.components.TetherPopoverMenu
import app.tether.design.components.TetherSearchField
import app.tether.design.tokens.TetherSpace
import app.tether.greeting.GreetingKind
import app.tether.greeting.ListGreeting

/**
 * Sessions: every session in one list, in three groups: Needs you, Running, and Earlier. The
 * filter chooses All, Pinned, Chats, or Archived. Search filters in place. A long press or the
 * Select item of a row menu starts selection, and the top bar then offers Pin and Archive for the
 * whole selection. [attentionCount] puts the dot on the menu button.
 */
@Composable
internal fun SessionsScreen(
    state: SessionsUiState,
    attentionCount: Int,
    model: SessionsViewModel,
    handlers: SessionsHandlers,
) {
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            when {
                state.selecting -> SessionsSelectionBar(state, model)
                state.searching -> SessionsSearchBar(state, model)
                else -> SessionsTitleBar(state, attentionCount, model, handlers)
            }
        },
        floatingActionButton = {
            if (!state.selecting) {
                TetherCreateButton(
                    contentDescription = stringResource(R.string.sessions_new),
                    onClick = handlers.onNewSession,
                    icon = TetherIcons.SquarePen,
                )
            }
        },
    ) { padding ->
        Box(modifier = Modifier.fillMaxSize().padding(padding)) {
            SessionsBody(state, model, handlers)
        }
    }
}

@Composable
private fun SessionsTitleBar(
    state: SessionsUiState,
    attentionCount: Int,
    model: SessionsViewModel,
    handlers: SessionsHandlers,
) {
    var filterOpen by remember { mutableStateOf(false) }
    TetherLargeTitleBar(
        title = stringResource(R.string.route_sessions_title),
        navigationIcon = {
            AttentionIconButton(
                icon = TetherIcons.Menu,
                hasAttention = attentionCount > 0,
                contentDescription = menuDescription(attentionCount),
                onClick = handlers.onOpenMenu,
            )
        },
        actions = {
            TetherIconButton(
                icon = TetherIcons.Search,
                contentDescription = stringResource(R.string.sessions_search_action),
                onClick = { model.setSearching(true) },
            )
            Box {
                AttentionIconButton(
                    icon = TetherIcons.ListFilter,
                    hasAttention = state.filter != SessionsFilter.All,
                    contentDescription = stringResource(R.string.sessions_filter_action),
                    onClick = { filterOpen = true },
                )
                FilterMenu(
                    expanded = filterOpen,
                    current = state.filter,
                    onDismiss = { filterOpen = false },
                    onChoose = model::setFilter,
                )
            }
        },
    )
}

@Composable
private fun FilterMenu(
    expanded: Boolean,
    current: SessionsFilter,
    onDismiss: () -> Unit,
    onChoose: (SessionsFilter) -> Unit,
) {
    TetherPopoverMenu(expanded = expanded, onDismiss = onDismiss) {
        SessionsFilter.entries.forEach { filter ->
            TetherPopoverItem(
                label = stringResource(filter.label()),
                selected = filter == current,
                onClick = {
                    onDismiss()
                    onChoose(filter)
                },
            )
        }
    }
}

private fun SessionsFilter.label(): Int =
    when (this) {
        SessionsFilter.All -> R.string.sessions_filter_all
        SessionsFilter.Pinned -> R.string.sessions_filter_pinned
        SessionsFilter.Chats -> R.string.sessions_filter_chats
        SessionsFilter.Archived -> R.string.sessions_filter_archived
    }

@Composable
private fun SessionsSearchBar(
    state: SessionsUiState,
    model: SessionsViewModel,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.statusBars)
                .padding(end = TetherSpace.space4, top = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TetherIconButton(
            icon = TetherIcons.ArrowLeft,
            contentDescription = stringResource(R.string.sessions_search_close),
            onClick = { model.setSearching(false) },
        )
        TetherSearchField(
            value = state.query,
            onValueChange = model::onQueryChange,
            placeholder = stringResource(R.string.drawer_search_placeholder),
            clearLabel = stringResource(R.string.home_search_clear),
        )
    }
}

@Composable
private fun SessionsSelectionBar(
    state: SessionsUiState,
    model: SessionsViewModel,
) {
    val rows = state.selectedSessions
    SelectionTopBar(
        title = pluralStringResource(R.plurals.sessions_selected, rows.size, rows.size),
        closeDescription = stringResource(R.string.sessions_selection_close),
        onClose = model::clearSelection,
        actions = {
            val archived = state.filter == SessionsFilter.Archived
            if (!archived) PinSelectedButton(allPinned = rows.all { it.pinned }, model = model)
            ArchiveSelectedButton(archived = archived, model = model)
        },
    )
}

@Composable
private fun PinSelectedButton(
    allPinned: Boolean,
    model: SessionsViewModel,
) {
    TetherIconButton(
        icon = if (allPinned) TetherIcons.PinOff else TetherIcons.Pin,
        contentDescription =
            stringResource(if (allPinned) R.string.sessions_unpin else R.string.sessions_pin),
        onClick = { model.pinSelected(!allPinned) },
    )
}

@Composable
private fun ArchiveSelectedButton(
    archived: Boolean,
    model: SessionsViewModel,
) {
    TetherIconButton(
        icon = if (archived) TetherIcons.RefreshCw else TetherIcons.Archive,
        contentDescription =
            stringResource(
                if (archived) R.string.sessions_unarchive else R.string.sessions_archive,
            ),
        onClick = { model.archiveSelected(!archived) },
    )
}

@Composable
private fun SessionsBody(
    state: SessionsUiState,
    model: SessionsViewModel,
    handlers: SessionsHandlers,
) {
    val noRows = state.groups.isEmpty && state.update == null
    if (state.loading) return
    if (noRows) {
        SessionsEmpty(state)
        return
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = TetherSpace.space16 + TetherSpace.space8),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space0_5),
    ) {
        if (state.failed) {
            item(key = "failed") {
                InlineBanner(
                    text = stringResource(R.string.sessions_failed),
                    tone = BannerTone.Danger,
                    actionLabel = stringResource(R.string.gaps_dismiss),
                    onAction = model::dismissFailure,
                    modifier = Modifier.padding(horizontal = TetherSpace.space4),
                )
            }
        }
        sessionGroupItems(state, model, handlers)
    }
}

private fun LazyListScope.sessionGroupItems(
    state: SessionsUiState,
    model: SessionsViewModel,
    handlers: SessionsHandlers,
) {
    val archived = state.filter == SessionsFilter.Archived
    group(R.string.sessions_group_needs_you, state.groups.needsYou, state, model, handlers) {
        state.update?.let { update ->
            item(key = "update") { UpdateRow(row = update, onClick = handlers.onOpenAbout) }
        }
    }
    group(R.string.sessions_group_running, state.groups.running, state, model, handlers)
    group(
        if (archived) R.string.sessions_group_archived else R.string.sessions_group_earlier,
        state.groups.earlier,
        state,
        model,
        handlers,
    )
}

private fun LazyListScope.group(
    title: Int,
    rows: List<SessionSummary>,
    state: SessionsUiState,
    model: SessionsViewModel,
    handlers: SessionsHandlers,
    extra: LazyListScope.() -> Unit = {},
) {
    val hasExtra = title == R.string.sessions_group_needs_you && state.update != null
    if (rows.isEmpty() && !hasExtra) return
    item(key = "title-$title") { SectionTitle(text = stringResource(title)) }
    items(rows, key = { it.id }) { session ->
        SessionListRow(
            session = session,
            now = state.now,
            selecting = state.selecting,
            selected = session.id in state.selected,
            archived = state.filter == SessionsFilter.Archived,
            actions =
                SessionRowActions(
                    onOpen = { handlers.onOpenSession(session.id) },
                    onToggleSelected = { model.toggleSelected(session.id) },
                    onPin = { model.pin(session.id, !session.pinned) },
                    onArchive = {
                        model.archive(
                            session.id,
                            state.filter != SessionsFilter.Archived,
                        )
                    },
                    onRename = { handlers.onRename(session) },
                ),
        )
    }
    extra()
}

@Composable
private fun SessionsEmpty(state: SessionsUiState) {
    if (state.query.isBlank() && state.filter == SessionsFilter.All) {
        Box(
            modifier = Modifier.fillMaxSize().padding(TetherSpace.space4),
            contentAlignment = Alignment.Center,
        ) {
            ListGreeting(
                kind = GreetingKind.ListSessions,
                body = stringResource(R.string.sessions_empty_body),
            )
        }
        return
    }
    val text =
        when {
            state.query.isNotBlank() ->
                stringResource(
                    R.string.drawer_search_empty,
                    state.query.trim(),
                )
            state.filter == SessionsFilter.Pinned -> stringResource(R.string.sessions_empty_pinned)
            state.filter == SessionsFilter.Archived ->
                stringResource(R.string.sessions_empty_archived)
            else -> stringResource(R.string.sessions_empty_title)
        }
    Box(
        modifier = Modifier.fillMaxSize().padding(TetherSpace.space4),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
        ) {
            Text(
                text = text,
                style = MaterialTheme.typography.titleMedium,
                color = TetherTheme.colors.text,
            )
        }
    }
}

/** The menu button's description, with the count of sessions that need the user. */
@Composable
internal fun menuDescription(attentionCount: Int): String =
    if (attentionCount > 0) {
        pluralStringResource(R.plurals.menu_button_attention, attentionCount, attentionCount)
    } else {
        stringResource(R.string.menu_button)
    }
