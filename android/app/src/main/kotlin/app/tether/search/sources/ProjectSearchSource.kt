package app.tether.search.sources

import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageGateway
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Finds projects by name, archived projects too. The list comes from [StorageGateway.projects],
 * which reads the same project rows as the project lists, so the hidden chat workspace is never
 * listed. The archive state is only on that call, so it is the source for the "Archived" label.
 *
 * The core keeps no project description, so the snippet is always null.
 */
class ProjectSearchSource(
    private val storage: StorageGateway,
    private val archivedLabel: String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Projects

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        if (request.projectId != null) return emptyList()
        return withContext(Dispatchers.IO) {
            storage
                .projects()
                .filter { matchesQuery(request.query, it.name) }
                .take(SearchSource.MAX_PER_SOURCE)
                .map { it.toResult() }
        }
    }

    private fun ProjectStorage.toResult(): SearchResult =
        SearchResult(
            key = "project:$projectId",
            group = group,
            title = name,
            target = SearchTarget.Project(projectId),
            snippet = null,
            label = if (isArchived) archivedLabel else null,
        )
}
