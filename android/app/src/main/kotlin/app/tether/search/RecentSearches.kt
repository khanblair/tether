package app.tether.search

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.io.File

/** The most recent searches kept. */
const val MAX_RECENT_SEARCHES = 10

/** The words of past searches, newest first. */
interface RecentSearches {
    /** The saved searches, newest first. */
    val items: StateFlow<List<String>>

    /** Saves [query] at the top. The same words in any letter case move to the top. */
    fun add(query: String)

    /** Removes [query]. */
    fun remove(query: String)

    /** Removes every saved search. */
    fun clear()
}

/** [list] with [query] added at the top, no duplicates (ignoring case), and at most [max] items. */
fun pushRecent(
    list: List<String>,
    query: String,
    max: Int = MAX_RECENT_SEARCHES,
): List<String> {
    val clean = query.replace(Regex("\\s+"), " ").trim()
    if (clean.isEmpty()) return list
    return (listOf(clean) + list.filterNot { it.equals(clean, ignoreCase = true) }).take(max)
}

/**
 * Recent searches in a text file, one search per line. The file is in the app's files folder, so a
 * storage reset removes it. A file that cannot be read or written is treated as empty.
 */
class FileRecentSearches(
    private val file: File,
) : RecentSearches {
    private val state = MutableStateFlow(read())

    override val items: StateFlow<List<String>> = state.asStateFlow()

    override fun add(query: String) = write(pushRecent(state.value, query))

    override fun remove(query: String) {
        val clean = query.replace(Regex("\\s+"), " ").trim()
        write(state.value.filterNot { it.equals(clean, ignoreCase = true) })
    }

    override fun clear() = write(emptyList())

    private fun write(list: List<String>) {
        state.value = list
        runCatching {
            if (list.isEmpty()) {
                file.delete()
            } else {
                file.parentFile?.mkdirs()
                file.writeText(list.joinToString("\n"))
            }
        }
    }

    private fun read(): List<String> =
        runCatching { file.readLines().map(String::trim).filter(String::isNotEmpty) }
            .getOrDefault(emptyList())
            .take(MAX_RECENT_SEARCHES)
}
