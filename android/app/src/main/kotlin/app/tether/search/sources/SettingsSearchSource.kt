package app.tether.search.sources

import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.SettingsEntry
import app.tether.search.StringLookup
import app.tether.search.matchesQuery
import app.tether.search.queryTerms

/**
 * Finds settings rows in a fixed list. A row matches when every typed word is in its title, its
 * section, or its extra words. A title that starts with the first typed word comes first. The label
 * is [path] applied to the section, for example "Settings > Battery". A tap opens the screen.
 */
class SettingsSearchSource(
    private val entries: List<SettingsEntry>,
    private val lookup: StringLookup,
    private val path: (section: String) -> String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Settings

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val first = queryTerms(request.query).firstOrNull().orEmpty()
        return entries
            .withIndex()
            .mapNotNull { (index, entry) ->
                val title = lookup.text(entry.title)
                val section = lookup.text(entry.section)
                val words = entry.words?.let(lookup::text)
                if (!matchesQuery(request.query, title, section, words)) return@mapNotNull null
                val result =
                    SearchResult(
                        key = "setting:$index",
                        group = group,
                        title = title,
                        target = SearchTarget.Screen(entry.route),
                        label = path(section),
                    )
                result to title.lowercase().startsWith(first)
            }.sortedByDescending { it.second }
            .map { it.first }
            .take(SearchSource.MAX_PER_SOURCE)
    }
}
