package app.tether.search.sources

import app.tether.schedules.ScheduleGateway
import app.tether.schedules.ScheduleTask
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import app.tether.search.snippetAround

/**
 * Finds scheduled tasks by title and prompt, paused and finished ones included, in the order the
 * gateway gives them. The gateway's [ScheduleGateway.list] is already suspend and runs its own
 * blocking work. [offLabel] is the state word of a task that is turned off, as the library shows
 * it; an enabled task has no label.
 */
class ScheduleSearchSource(
    private val schedules: ScheduleGateway,
    private val offLabel: String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Schedules

    override suspend fun search(request: SearchRequest): List<SearchResult> =
        schedules
            .list()
            .filter { matchesQuery(request.query, it.draft.title, it.draft.prompt) }
            .take(SearchSource.MAX_PER_SOURCE)
            .map { result(it, request.query) }

    private fun result(
        task: ScheduleTask,
        query: String,
    ): SearchResult =
        SearchResult(
            key = "schedule:${task.id}",
            group = SearchGroup.Schedules,
            title = task.draft.title.ifBlank { task.id },
            target = SearchTarget.Schedule(task.id),
            snippet = snippetAround(task.draft.prompt, query),
            label = if (task.enabled) null else offLabel,
        )
}
