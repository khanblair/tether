package app.tether.artifacts

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.FilterGroup
import app.tether.design.components.FilterOption
import app.tether.design.components.TetherFilterMenu

/**
 * The library's filter and sort button, at the top right: All, the five formats, and Editor for
 * the old artifacts, then the sort order. The dot shows while either one is not its default.
 */
@Composable
internal fun ArtifactFilterMenu(
    state: ArtifactLibraryState,
    model: ArtifactLibraryViewModel,
) {
    val filters =
        listOf<LibraryFilter>(LibraryFilter.All) +
            ArtifactFormat.entries.map { LibraryFilter.Format(it) } +
            LibraryFilter.Editor
    TetherFilterMenu(
        contentDescription = stringResource(R.string.filter_menu_action),
        active = state.filter != LibraryFilter.All || state.sort != ArtifactSort.Recent,
        groups =
            listOf(
                FilterGroup(
                    title = stringResource(R.string.filter_menu_show),
                    options =
                        filters.map { filter ->
                            FilterOption(
                                label = stringResource(filter.labelRes()),
                                selected = filter == state.filter,
                            ) {
                                model.setFilter(filter)
                            }
                        },
                ),
                FilterGroup(
                    title = stringResource(R.string.filter_menu_sort),
                    options =
                        ArtifactSort.entries.map { sort ->
                            FilterOption(stringResource(sortLabelRes(sort)), sort == state.sort) {
                                model.setSort(sort)
                            }
                        },
                ),
            ),
    )
}
