package app.tether.search.sources

import app.tether.memory.SkillItem
import app.tether.memory.SkillsGateway
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Finds skills by folder, name, and description, in the order the Skills list gives them. The
 * folder is matched too, so a skill with an error and no name can still be found. The list gives
 * no skill body, so the body is not searched. [label] is the small text of every row.
 */
class SkillSearchSource(
    private val skills: SkillsGateway,
    private val label: String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Notes

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val items = withContext(Dispatchers.IO) { skills.list() }
        return items
            .filter { matchesQuery(request.query, it.folder, it.name, it.description) }
            .take(SearchSource.MAX_PER_SOURCE)
            .map { result(it) }
    }

    private fun result(skill: SkillItem): SearchResult =
        SearchResult(
            key = "skill:${skill.folder}",
            group = SearchGroup.Notes,
            title = skill.name.ifBlank { skill.folder },
            target = SearchTarget.Skill(skill.folder),
            snippet = skill.description.ifBlank { null },
            label = label,
        )
}
