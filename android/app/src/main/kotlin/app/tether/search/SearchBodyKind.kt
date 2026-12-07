package app.tether.search

/** What the results area shows: the recent searches, a hint, or the results of a query. */
enum class SearchBodyKind { Recents, Hint, Results }

/** Results when a query is typed; otherwise the recent searches when there are any. */
fun searchBodyKind(
    query: String,
    recents: List<String>,
): SearchBodyKind =
    when {
        query.isNotBlank() -> SearchBodyKind.Results
        recents.isNotEmpty() -> SearchBodyKind.Recents
        else -> SearchBodyKind.Hint
    }

/** The chip groups to show: all of them, or only the project-scoped ones for this project. */
fun visibleGroups(projectOnly: Boolean): List<SearchGroup> =
    SearchGroup.entries.filter { !projectOnly || it.projectScoped }

/**
 * True when a search has finished and no section has a row. A failed group still shows its
 * heading, so the screen can say both things.
 */
fun nothingFound(
    state: GlobalSearchState,
    sections: List<SearchSection>,
): Boolean = state.searched && sections.none { it.rows.isNotEmpty() }

/**
 * True when the chip of [group] should be dimmed: a query is typed, the group has no results,
 * and it is neither still loading nor failed. The All chip ([group] null) is never dimmed.
 */
fun chipDimmed(
    state: GlobalSearchState,
    group: SearchGroup?,
): Boolean {
    val part = group?.let { state.groups[it] }
    return state.query.isNotBlank() &&
        part != null &&
        part.results.isEmpty() &&
        !part.loading &&
        !part.failed
}
