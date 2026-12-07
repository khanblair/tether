package app.tether.search

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.TetherSearchField
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/**
 * The search screen for everything in the app. It searches every source at once and shows the
 * results in one list, grouped, with filter chips. [hasProject] offers the "This project" scope.
 * A tap on a result calls [onOpen] with what the result opens.
 */
@Composable
fun GlobalSearchScreen(
    viewModel: GlobalSearchViewModel,
    hasProject: Boolean,
    onBack: () -> Unit,
    onOpen: (SearchTarget) -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.search_title),
                navigationIcon = { BackButton(onBack) },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            TetherSearchField(
                value = state.query,
                onValueChange = viewModel::onQueryChange,
                placeholder = stringResource(R.string.search_placeholder),
                clearLabel = stringResource(R.string.home_search_clear),
                modifier = Modifier.padding(horizontal = TetherSpace.space4).focusRequester(focus),
                keyboardActions = KeyboardActions(onSearch = { viewModel.submit() }),
            )
            if (hasProject) {
                SearchScopeChips(
                    selected = state.scope,
                    onScope = viewModel::setScope,
                    modifier = Modifier.padding(horizontal = TetherSpace.space4),
                )
            }
            SearchFilterChips(
                state = state,
                onPick = viewModel::setFilter,
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
            SearchBody(state = state, viewModel = viewModel, onOpen = onOpen)
        }
    }
}

/** The list under the chips: the recent searches, a hint, or the results of the query. */
@Composable
private fun ColumnScope.SearchBody(
    state: GlobalSearchState,
    viewModel: GlobalSearchViewModel,
    onOpen: (SearchTarget) -> Unit,
) {
    LazyColumn(modifier = Modifier.weight(1f)) {
        when (searchBodyKind(state.query, state.recents)) {
            SearchBodyKind.Recents -> recentItems(state, viewModel)
            SearchBodyKind.Hint -> item(key = "hint") { HintLine() }
            SearchBodyKind.Results -> resultItems(state, viewModel, onOpen)
        }
    }
}

private fun LazyListScope.recentItems(
    state: GlobalSearchState,
    viewModel: GlobalSearchViewModel,
) {
    recentSearchItems(
        recents = state.recents,
        onUse = viewModel::useRecent,
        onRemove = viewModel::removeRecent,
        onClear = viewModel::clearRecents,
    )
}

private fun LazyListScope.resultItems(
    state: GlobalSearchState,
    viewModel: GlobalSearchViewModel,
    onOpen: (SearchTarget) -> Unit,
) {
    searchResultItems(
        state = state,
        sections = state.sections(),
        onResult = { result ->
            viewModel.resultOpened()
            onOpen(result.target)
        },
        onShowMore = viewModel::setFilter,
    )
}

@Composable
private fun HintLine() {
    Text(
        text = stringResource(R.string.search_hint),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
        modifier = Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
    )
}
