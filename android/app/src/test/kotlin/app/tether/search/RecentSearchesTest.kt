package app.tether.search

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

private const val OVER_LIMIT = MAX_RECENT_SEARCHES + 2
private const val RECENT_FILE_NAME = "recent.txt"

class RecentSearchesTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun recentFile(): File = File(folder.root, RECENT_FILE_NAME)

    @Test
    fun push_puts_the_newest_search_first() {
        assertEquals(listOf("c", "b", "a"), pushRecent(listOf("b", "a"), "c"))
    }

    @Test
    fun push_moves_a_duplicate_in_another_case_to_the_top_with_the_new_spelling() {
        assertEquals(listOf("dark", "wifi"), pushRecent(listOf("Dark", "wifi"), "dark"))
    }

    @Test
    fun push_keeps_at_most_ten_searches() {
        val full = (1..MAX_RECENT_SEARCHES).map { "old $it" }
        val pushed = pushRecent(full, "new")
        assertEquals(MAX_RECENT_SEARCHES, pushed.size)
        assertEquals("new", pushed.first())
        assertFalse(pushed.contains("old $MAX_RECENT_SEARCHES"))
    }

    @Test
    fun push_ignores_a_blank_search() {
        assertEquals(listOf("a"), pushRecent(listOf("a"), "   "))
    }

    @Test
    fun push_collapses_spaces() {
        assertEquals(listOf("dark mode"), pushRecent(emptyList(), "  dark   mode "))
    }

    @Test
    fun file_keeps_newest_first_and_writes_one_line_each() {
        val recents = FileRecentSearches(recentFile())
        recents.add("a")
        recents.add("b")
        assertEquals(listOf("b", "a"), recents.items.value)
        assertEquals(listOf("b", "a"), recentFile().readLines())
    }

    @Test
    fun file_moves_a_duplicate_in_another_case_to_the_top() {
        val recents = FileRecentSearches(recentFile())
        recents.add("Dark")
        recents.add("wifi")
        recents.add("dark")
        assertEquals(listOf("dark", "wifi"), recents.items.value)
    }

    @Test
    fun file_keeps_at_most_ten_searches() {
        val recents = FileRecentSearches(recentFile())
        (1..OVER_LIMIT).forEach { recents.add("k$it") }
        assertEquals(MAX_RECENT_SEARCHES, recents.items.value.size)
        assertEquals("k$OVER_LIMIT", recents.items.value.first())
    }

    @Test
    fun file_ignores_a_blank_search_and_creates_no_file() {
        val recents = FileRecentSearches(recentFile())
        recents.add(" ")
        assertTrue(recents.items.value.isEmpty())
        assertFalse(recentFile().exists())
    }

    @Test
    fun remove_ignores_letter_case() {
        val recents = FileRecentSearches(recentFile())
        recents.add("Dark")
        recents.remove("DARK")
        assertTrue(recents.items.value.isEmpty())
    }

    @Test
    fun remove_finds_a_search_that_was_saved_with_extra_spaces() {
        val recents = FileRecentSearches(recentFile())
        recents.add("dark  mode")
        recents.remove("dark  mode")
        assertTrue(recents.items.value.isEmpty())
    }

    @Test
    fun clear_empties_the_list_and_deletes_the_file() {
        val recents = FileRecentSearches(recentFile())
        recents.add("a")
        assertTrue(recentFile().exists())
        recents.clear()
        assertTrue(recents.items.value.isEmpty())
        assertFalse(recentFile().exists())
    }

    @Test
    fun a_new_instance_reads_the_saved_list() {
        FileRecentSearches(recentFile()).apply {
            add("a")
            add("b")
        }
        assertEquals(listOf("b", "a"), FileRecentSearches(recentFile()).items.value)
    }

    @Test
    fun a_new_instance_reads_at_most_ten_lines() {
        recentFile().writeText((1..OVER_LIMIT).joinToString("\n") { "k$it" })
        assertEquals(MAX_RECENT_SEARCHES, FileRecentSearches(recentFile()).items.value.size)
    }

    @Test
    fun a_missing_file_gives_an_empty_list() {
        assertTrue(FileRecentSearches(recentFile()).items.value.isEmpty())
    }

    @Test
    fun an_unreadable_file_gives_an_empty_list() {
        val directory = folder.newFolder("not-a-file")
        assertTrue(FileRecentSearches(directory).items.value.isEmpty())
    }
}
