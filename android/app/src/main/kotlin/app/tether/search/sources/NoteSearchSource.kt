package app.tether.search.sources

import app.tether.memory.MemoryFile
import app.tether.memory.MemoryGateway
import app.tether.memory.VaultGateway
import app.tether.memory.VaultNote
import app.tether.memory.splitEntries
import app.tether.nav.MEMORY_ROUTE
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.matchesQuery
import app.tether.search.snippetAround
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val FRONTMATTER = Regex("^---\\n.*?\\n---\\n?", RegexOption.DOT_MATCHES_ALL)

/**
 * The small texts of the note results. [memory] is the label of a memory file. [agentFile] and
 * [userFile] are the names of the two memory files, as the Memory screen shows them.
 */
data class NoteSearchLabels(
    val memory: String,
    val agentFile: String,
    val userFile: String,
)

/**
 * Finds the vault notes and the two memory files. A memory file is one result when its name or
 * text matches; its snippet is the first entry that matches. Memory results come first, so the
 * vault search gets the rest of the limit and a large vault cannot push them out. Vault rows come
 * from the core search, best first, and are passed on as the core returns them. Blocking calls
 * run on [Dispatchers.IO].
 */
class NoteSearchSource(
    private val vault: VaultGateway,
    private val memory: MemoryGateway,
    private val labels: NoteSearchLabels,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Notes

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val memories = MemoryFile.entries.mapNotNull { file -> memoryResult(file, request.query) }
        val notes = vaultResults(request.query, SearchSource.MAX_PER_SOURCE - memories.size)
        return memories + notes
    }

    private suspend fun memoryResult(
        file: MemoryFile,
        query: String,
    ): SearchResult? {
        val name = fileName(file)
        val text = withContext(Dispatchers.IO) { memory.read(file) }
        if (!matchesQuery(query, name, text)) return null
        return SearchResult(
            key = "memory:${file.name}",
            group = SearchGroup.Notes,
            title = name,
            target = SearchTarget.Screen(MEMORY_ROUTE),
            snippet = splitEntries(text).firstNotNullOfOrNull { snippetAround(it, query) },
            label = labels.memory,
        )
    }

    private suspend fun vaultResults(
        query: String,
        limit: Int,
    ): List<SearchResult> {
        val rows = withContext(Dispatchers.IO) { vault.search(query, limit) }
        return rows.take(limit).map { vaultResult(it, query) }
    }

    private fun vaultResult(
        note: VaultNote,
        query: String,
    ): SearchResult =
        SearchResult(
            key = "note:${note.path}",
            group = SearchGroup.Notes,
            title = note.title.ifBlank { note.path.substringAfterLast('/') },
            target = SearchTarget.Note(note.path),
            snippet = snippetAround(note.source.replaceFirst(FRONTMATTER, ""), query),
            label = null,
        )

    private fun fileName(file: MemoryFile): String =
        when (file) {
            MemoryFile.Memory -> labels.agentFile
            MemoryFile.User -> labels.userFile
        }
}
