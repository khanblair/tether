package app.tether.search

/** How many rows a group shows before "Show more", when no filter is picked. */
const val SECTION_PREVIEW = 8

/** What one group has so far. [loading] is true while any of its sources is still searching. */
data class GroupState(
    val results: List<SearchResult> = emptyList(),
    val loading: Boolean = false,
    val failed: Boolean = false,
)

/**
 * The search screen's state. [filter] is the chip that is picked, or null for All. [searched] is
 * true once every source has answered for [query]. [recents] are the saved searches.
 */
data class GlobalSearchState(
    val query: String = "",
    val scope: SearchScope = SearchScope.ALL_PROJECTS,
    val filter: SearchGroup? = null,
    val groups: Map<SearchGroup, GroupState> = emptyMap(),
    val searched: Boolean = false,
    val recents: List<String> = emptyList(),
)

/** One heading and its rows. [hiddenCount] rows are left out until the group is picked. */
data class SearchSection(
    val group: SearchGroup,
    val rows: List<SearchResult>,
    val hiddenCount: Int,
    val loading: Boolean,
    val failed: Boolean,
)

/**
 * The sections to show, in the order of the chips. A group with no rows, no spinner, and no
 * failure is left out. With a [GlobalSearchState.filter], only that group shows, with every row.
 */
fun GlobalSearchState.sections(): List<SearchSection> =
    SearchGroup.entries.mapNotNull { group ->
        val state = groups[group] ?: return@mapNotNull null
        if (filter != null && filter != group) return@mapNotNull null
        if (state.results.isEmpty() && !state.loading && !state.failed) return@mapNotNull null
        val rows = if (filter == group) state.results else state.results.take(SECTION_PREVIEW)
        SearchSection(group, rows, state.results.size - rows.size, state.loading, state.failed)
    }

/** The number of results in [group], for the count a chip can show. */
fun GlobalSearchState.countOf(group: SearchGroup): Int = groups[group]?.results?.size ?: 0
