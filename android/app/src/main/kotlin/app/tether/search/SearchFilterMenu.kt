package app.tether.search

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.FilterGroup
import app.tether.design.components.FilterOption
import app.tether.design.components.TetherFilterMenu

/**
 * The search filter button, at the top right. It holds the scope ("This project" and "All
 * projects", only when [hasProject]) and the groups: All, then one row per group in the order of
 * the enum, each with its count when the count is above 0. Only the project-scoped groups show
 * when the scope is this project. A group with no results while a query is typed is greyed. The
 * dot shows while a group is picked or the scope is not the one the screen opened with.
 */
@Composable
fun SearchFilterMenu(
    state: GlobalSearchState,
    hasProject: Boolean,
    onScope: (SearchScope) -> Unit,
    onPick: (SearchGroup?) -> Unit,
) {
    val groups = visibleGroups(projectOnly = state.scope == SearchScope.THIS_PROJECT)
    val show =
        listOf(
            FilterOption(
                label = stringResource(R.string.search_chip_all),
                selected = state.filter == null,
                onClick = { onPick(null) },
            ),
        ) +
            groups.map { group ->
                FilterOption(
                    label = chipLabel(stringResource(groupLabelRes(group)), state.countOf(group)),
                    selected = state.filter == group,
                    enabled = !chipDimmed(state, group),
                    onClick = { onPick(group) },
                )
            }
    val scope =
        if (hasProject) {
            listOf(
                FilterGroup(
                    title = stringResource(R.string.search_menu_scope),
                    options =
                        SearchScope.entries.map { scopeOption(it, state, onScope) },
                ),
            )
        } else {
            emptyList()
        }
    TetherFilterMenu(
        contentDescription = stringResource(R.string.filter_menu_filter_action),
        active =
            state.filter != null || (hasProject && state.scope != SearchScope.THIS_PROJECT),
        groups = scope + FilterGroup(stringResource(R.string.filter_menu_show), show),
    )
}

@Composable
private fun scopeOption(
    scope: SearchScope,
    state: GlobalSearchState,
    onScope: (SearchScope) -> Unit,
): FilterOption =
    FilterOption(
        label =
            stringResource(
                if (scope == SearchScope.THIS_PROJECT) {
                    R.string.search_scope_project
                } else {
                    R.string.search_scope_all
                },
            ),
        selected = state.scope == scope,
        onClick = { onScope(scope) },
    )

/** The name of a group row, with its count after it when the count is above 0. */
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
