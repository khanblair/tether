package app.tether.search

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.components.ChipTone
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace

private const val DIMMED_ALPHA = 0.5f
private const val FULL_ALPHA = 1f

/** The "This project" and "All projects" choice. The picked one has a check and a label. */
@Composable
fun SearchScopeChips(
    selected: SearchScope,
    onScope: (SearchScope) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        SearchChip(
            label = stringResource(R.string.search_scope_project),
            picked = selected == SearchScope.THIS_PROJECT,
            onClick = { onScope(SearchScope.THIS_PROJECT) },
        )
        SearchChip(
            label = stringResource(R.string.search_scope_all),
            picked = selected == SearchScope.ALL_PROJECTS,
            onClick = { onScope(SearchScope.ALL_PROJECTS) },
        )
    }
}

/**
 * The row of filter chips: All, then one chip per group in the order of the enum. Only the
 * project-scoped groups show when the scope is this project. A chip with no results while a
 * query is typed is dimmed but still tapped.
 */
@Composable
fun SearchFilterChips(
    state: GlobalSearchState,
    onPick: (SearchGroup?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val groups = visibleGroups(projectOnly = state.scope == SearchScope.THIS_PROJECT)
    Row(
        modifier = modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        SearchChip(
            label = stringResource(R.string.search_chip_all),
            picked = state.filter == null,
            onClick = { onPick(null) },
        )
        groups.forEach { group ->
            SearchChip(
                label = chipLabel(stringResource(groupLabelRes(group)), state.countOf(group)),
                picked = state.filter == group,
                dimmed = chipDimmed(state, group),
                onClick = { onPick(group) },
            )
        }
    }
}

/** The name of a group chip, with its count after it when the count is above 0. */
@Composable
private fun chipLabel(
    name: String,
    count: Int,
): String =
    if (count > 0) {
        stringResource(R.string.search_chip_count, name, count)
    } else {
        name
    }

@Composable
private fun SearchChip(
    label: String,
    picked: Boolean,
    onClick: () -> Unit,
    dimmed: Boolean = false,
) {
    TetherChip(
        label = label,
        tone = ChipTone.Neutral,
        leadingIcon = if (picked) TetherIcons.CircleCheck else null,
        onClick = onClick,
        modifier =
            Modifier
                .semantics { selected = picked }
                .alpha(if (dimmed) DIMMED_ALPHA else FULL_ALPHA),
    )
}
