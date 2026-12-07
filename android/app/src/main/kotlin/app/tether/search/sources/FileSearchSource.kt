package app.tether.search.sources

import app.tether.files.FileTextHit
import app.tether.files.FilesGateway
import app.tether.home.ProjectGateway
import app.tether.home.ProjectInfo
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import app.tether.search.snippetAround
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

private const val RECENT_PROJECTS = 20
private const val PARALLEL_CALLS = 4
private const val NAME_LIMIT = 5
private const val TEXT_LIMIT = 5

/**
 * Finds files in the projects, by file name and by the lines of their text. With a project in the
 * request, only that project is searched. Otherwise the 20 most recently used projects are. Name
 * matches come first, then text matches. A project whose calls fail is skipped, and the search
 * throws only when every project fails.
 */
class FileSearchSource(
    private val files: FilesGateway,
    private val projects: ProjectGateway,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Files

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val chosen = chooseProjects(request.projectId)
        val gate = Semaphore(PARALLEL_CALLS)
        val outcomes =
            coroutineScope {
                chosen
                    .map { project ->
                        async { gate.withPermit { searchProject(project, request.query) } }
                    }.awaitAll()
            }
        if (outcomes.isNotEmpty() && outcomes.all { it.failed }) {
            error("Every file search failed")
        }
        val results = outcomes.flatMap { it.nameResults } + outcomes.flatMap { it.textResults }
        return results.take(SearchSource.MAX_PER_SOURCE)
    }

    private suspend fun chooseProjects(projectId: String?): List<ProjectInfo> =
        withContext(Dispatchers.IO) {
            if (projectId != null) {
                listOfNotNull(projects.load(projectId))
            } else {
                projects.list().sortedByDescending { it.lastActivityMs }.take(RECENT_PROJECTS)
            }
        }

    private suspend fun searchProject(
        project: ProjectInfo,
        query: String,
    ): ProjectOutcome {
        val names =
            guarded {
                withContext(Dispatchers.IO) {
                    files.searchFileNames(project.id, query, NAME_LIMIT)
                }
            }
        val lines =
            guarded {
                withContext(Dispatchers.IO) {
                    files.searchFileText(project.id, query, TEXT_LIMIT)
                }
            }
        val nameHits =
            names
                .orEmpty()
                .distinct()
                .filter { matchesQuery(query, it) }
                .take(NAME_LIMIT)
        val lineHits =
            lines
                .orEmpty()
                .filter { matchesQuery(query, it.text) }
                .distinctBy { it.path }
                .take(TEXT_LIMIT)
        val lineByPath = lineHits.associateBy { it.path }
        return ProjectOutcome(
            failed = names == null && lines == null,
            nameResults =
                nameHits.map { path -> fileResult(project, path, lineByPath[path], query) },
            textResults =
                lineHits
                    .filter { hit -> hit.path !in nameHits }
                    .map { hit -> fileResult(project, hit.path, hit, query) },
        )
    }

    private fun fileResult(
        project: ProjectInfo,
        path: String,
        hit: FileTextHit?,
        query: String,
    ): SearchResult =
        SearchResult(
            key = "file:${project.id}:$path",
            group = SearchGroup.Files,
            title = path.substringAfterLast('/'),
            target = SearchTarget.File(project.id, path, hit?.line),
            snippet = snippetOf(hit, query) ?: folderOf(path),
            label = project.name,
        )

    private fun snippetOf(
        hit: FileTextHit?,
        query: String,
    ): String? = hit?.let { snippetAround(it.text, query) ?: it.text.trim() }

    private fun folderOf(path: String): String? = path.substringBeforeLast('/', "").ifEmpty { null }

    /** What one project answered. [failed] is true when both of its calls threw. */
    private class ProjectOutcome(
        val failed: Boolean,
        val nameResults: List<SearchResult>,
        val textResults: List<SearchResult>,
    )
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
