package app.tether.search.sources

import app.tether.home.ProjectGateway
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import app.tether.search.snippetAround
import app.tether.session.SearchHit
import app.tether.session.SessionGateway
import app.tether.session.SessionInfo
import app.tether.session.SessionSettingsGateway
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val TRANSCRIPT_LIMIT = 60

/**
 * Finds sessions and chats by title and by message text. A title match comes first, newest
 * activity first. Then come message matches, in the order the core returns them, one per session.
 * A session found by both shows once, as a title result with its message text as the snippet.
 *
 * With a project in scope, only that project's live sessions are searched. Its name is the label.
 */
class SessionSearchSource(
    private val projects: ProjectGateway,
    private val sessions: SessionGateway,
    private val transcripts: SessionSettingsGateway,
    private val labels: Labels,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Sessions

    /** The label texts. [archivedChat] is the label of an archived chat: "Archived, Chat". */
    data class Labels(
        val archived: String,
        val chat: String,
        val archivedChat: String,
    )

    /** One session as the title scan sees it. [projectName] is null for a chat. */
    private data class Entry(
        val id: String,
        val title: String,
        val projectName: String?,
        val isChat: Boolean,
        val archived: Boolean,
        val updatedAtMs: Long,
    )

    override suspend fun search(request: SearchRequest): List<SearchResult> =
        withContext(Dispatchers.IO) {
            val projectId = request.projectId
            if (projectId == null) {
                searchEverything(request.query)
            } else {
                searchProject(projectId, request.query)
            }
        }

    private fun searchEverything(query: String): List<SearchResult> {
        val entries = listEntries()
        val entriesById = entries.associateBy { it.id }
        val hits = transcripts.searchTranscripts(query, TRANSCRIPT_LIMIT)
        val snippets = snippetsBySession(hits, query)
        val titled =
            entries
                .filter { matchesQuery(query, it.title, it.projectName) }
                .sortedByDescending { it.updatedAtMs }
        val titledIds = titled.map { it.id }.toSet()
        val titleResults =
            titled.map { entry ->
                sessionResult(entry.id, entry.title, snippets[entry.id], entry.label())
            }
        val messageResults =
            hits
                .filter { it.sessionId !in titledIds }
                .distinctBy { it.sessionId }
                .map { hit ->
                    sessionResult(
                        hit.sessionId,
                        hit.sessionTitle,
                        snippets[hit.sessionId],
                        entriesById[hit.sessionId]?.label(),
                    )
                }
        return (titleResults + messageResults).take(SearchSource.MAX_PER_SOURCE)
    }

    private fun searchProject(
        projectId: String,
        query: String,
    ): List<SearchResult> {
        val name = projects.load(projectId)?.name
        val hits = transcripts.searchSessions(projectId, query).distinctBy { it.sessionId }
        val (titled, others) = hits.partition { matchesQuery(query, it.sessionTitle) }
        return (titled + others)
            .map { sessionResult(it.sessionId, it.sessionTitle, null, name) }
            .take(SearchSource.MAX_PER_SOURCE)
    }

    /** Every project session, archived ones too, then every chat and archived chat. */
    private fun listEntries(): List<Entry> {
        val projectEntries =
            projects.list().flatMap { project ->
                val live = sessions.listSessions(project.id)
                val archived = sessions.listArchived(project.id)
                live.map { it.toEntry(project.name, archived = false, isChat = false) } +
                    archived.map { it.toEntry(project.name, archived = true, isChat = false) }
            }
        val chats = sessions.listChatSessions()
        val archivedChats = sessions.listArchivedChats()
        return projectEntries +
            chats.map { it.toEntry(null, archived = false, isChat = true) } +
            archivedChats.map { it.toEntry(null, archived = true, isChat = true) }
    }

    private fun SessionInfo.toEntry(
        projectName: String?,
        archived: Boolean,
        isChat: Boolean,
    ): Entry =
        Entry(
            id = id,
            title = title,
            projectName = projectName,
            isChat = isChat,
            archived = archived,
            updatedAtMs = updatedAtMs,
        )

    private fun Entry.label(): String? =
        when {
            isChat && archived -> labels.archivedChat
            isChat -> labels.chat
            archived -> labels.archived
            else -> projectName
        }

    /** The first message snippet of each session in [hits], or null when the text has no match. */
    private fun snippetsBySession(
        hits: List<SearchHit>,
        query: String,
    ): Map<String, String?> =
        hits
            .distinctBy { it.sessionId }
            .associate { it.sessionId to snippetAround(it.matchText, query) }

    private fun sessionResult(
        id: String,
        title: String,
        snippet: String?,
        label: String?,
    ): SearchResult =
        SearchResult(
            key = "session:$id",
            group = group,
            title = title,
            target = SearchTarget.Session(id),
            snippet = snippet,
            label = label,
        )
}
