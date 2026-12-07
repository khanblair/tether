package app.tether.search

/** Which sessions and files a search covers. */
enum class SearchScope { THIS_PROJECT, ALL_PROJECTS }

/**
 * The kind of a result. Each group has a heading and a filter chip, in this order. [projectScoped]
 * groups are the only ones searched when the scope is [SearchScope.THIS_PROJECT].
 */
enum class SearchGroup(
    val projectScoped: Boolean,
) {
    Sessions(true),
    Projects(false),
    Files(true),
    Artifacts(false),
    Notes(false),
    Schedules(false),
    Settings(false),
}

/** What a tap on a result opens. The nav layer turns each one into a route. */
sealed interface SearchTarget {
    /** A session or chat. */
    data class Session(
        val sessionId: String,
    ) : SearchTarget

    /** The home of a project. */
    data class Project(
        val projectId: String,
    ) : SearchTarget

    /** A file in a project. [line] is one-based, or null for the top of the file. */
    data class File(
        val projectId: String,
        val path: String,
        val line: Int? = null,
    ) : SearchTarget

    /** An artifact. [agentMade] opens the viewer, otherwise the old editor. */
    data class Artifact(
        val artifactId: String,
        val agentMade: Boolean,
    ) : SearchTarget

    /** A vault note, by its path in the vault. */
    data class Note(
        val path: String,
    ) : SearchTarget

    /** A skill, by its folder name. */
    data class Skill(
        val folder: String,
    ) : SearchTarget

    /** A scheduled task. */
    data class Schedule(
        val scheduleId: String,
    ) : SearchTarget

    /** Any screen that has a plain route, such as a settings screen. */
    data class Screen(
        val route: String,
    ) : SearchTarget
}

/**
 * One row in the result list. [key] is unique in the whole list. [snippet] is one line with the
 * matched words in it, or null. [label] is the small text at the end of the row: a project name,
 * "Archived", or a screen path such as "Settings > Battery".
 */
data class SearchResult(
    val key: String,
    val group: SearchGroup,
    val title: String,
    val target: SearchTarget,
    val snippet: String? = null,
    val label: String? = null,
)

/** One search. [projectId] is set only when the scope is a single project. */
data class SearchRequest(
    val query: String,
    val projectId: String? = null,
)

/**
 * Finds the results of one [group]. A source returns at most [MAX_PER_SOURCE] results, best
 * first, and throws when it cannot search. The view model gives each source 4 seconds and keeps a
 * failure inside its own group.
 */
interface SearchSource {
    /** The group every result of this source belongs to. */
    val group: SearchGroup

    /** The results for [request]. The query is trimmed and not blank. */
    suspend fun search(request: SearchRequest): List<SearchResult>

    companion object {
        /** The most results one source returns. */
        const val MAX_PER_SOURCE = 30
    }
}
