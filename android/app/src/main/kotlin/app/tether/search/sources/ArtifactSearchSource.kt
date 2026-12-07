package app.tether.search.sources

import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactGateway
import app.tether.artifacts.ArtifactKind
import app.tether.artifacts.TextArtifactGateway
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.snippetAround
import kotlinx.coroutines.CancellationException

private const val BODY_SNIPPET_LIMIT = 5

/**
 * Finds artifacts by title, description, tags, and the body of agent-made text. The core does the
 * matching, so every row it returns is a result. Newest first. The first few agent-made results
 * get a snippet from their body. A body that cannot be loaded leaves the snippet empty.
 *
 * [formatLabel] and [kindLabel] give the text of the small label, so a unit test needs no
 * Android resources.
 */
class ArtifactSearchSource(
    private val artifacts: ArtifactGateway,
    private val bodies: TextArtifactGateway,
    private val formatLabel: (ArtifactFormat) -> String,
    private val kindLabel: (ArtifactKind) -> String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Artifacts

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val rows =
            artifacts
                .list(query = request.query)
                .sortedByDescending { it.updatedAtSeconds }
                .take(SearchSource.MAX_PER_SOURCE)
        val withBody =
            rows
                .filter { it.kind == ArtifactKind.Text }
                .take(BODY_SNIPPET_LIMIT)
                .map { it.id }
                .toSet()
        return rows.map { row ->
            val agentMade = row.kind == ArtifactKind.Text
            SearchResult(
                key = "artifact:${row.id}",
                group = SearchGroup.Artifacts,
                title = row.title,
                target = SearchTarget.Artifact(row.id, agentMade),
                snippet = if (row.id in withBody) bodySnippet(row.id, request.query) else null,
                label = if (agentMade) row.format?.let(formatLabel) else kindLabel(row.kind),
            )
        }
    }

    private suspend fun bodySnippet(
        id: String,
        query: String,
    ): String? = guarded { snippetAround(bodies.get(id).text, query) }
}

/** Runs [block] and returns its value, or null when it throws. A cancellation is passed on. */
@Suppress("TooGenericExceptionCaught")
private suspend fun <T> guarded(block: suspend () -> T): T? =
    try {
        block()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }
