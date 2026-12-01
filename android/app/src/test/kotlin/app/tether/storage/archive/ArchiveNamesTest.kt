package app.tether.storage.archive

import app.tether.storage.NotArchived
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ArchiveNamesTest {
    @Test
    fun a_plain_project_name_becomes_the_zip_name() {
        assertEquals("My App.zip", suggestedArchiveName("My App"))
    }

    @Test
    fun characters_outside_letters_digits_space_dash_dot_and_underscore_are_removed() {
        assertEquals("abc.zip", suggestedArchiveName("a/b:c*?"))
        assertEquals("Café_v1.2-beta.zip", suggestedArchiveName("Café_v1.2-beta"))
    }

    @Test
    fun a_name_with_nothing_usable_falls_back_to_project() {
        assertEquals("project.zip", suggestedArchiveName(""))
        assertEquals("project.zip", suggestedArchiveName("   "))
        assertEquals("project.zip", suggestedArchiveName("/:*?"))
    }

    @Test
    fun the_name_part_is_at_most_80_characters() {
        assertEquals(
            "x".repeat(SUGGESTED_NAME_MAX_CHARS) + ".zip",
            suggestedArchiveName("x".repeat(100)),
        )
    }

    @Test
    fun the_not_archived_list_shows_the_biggest_five_and_says_more_exist() {
        val entries = (1..7).map { NotArchived("dir$it", it * 10L) }
        val summary = summarizeNotArchived(entries)
        assertEquals(listOf(70L, 60L, 50L, 40L, 30L), summary.shown.map { it.bytes })
        assertTrue(summary.hasMore)
    }

    @Test
    fun five_or_fewer_entries_are_all_shown_with_no_more_line() {
        val entries = listOf(NotArchived(".env", 12L), NotArchived("node_modules", 900L))
        val summary = summarizeNotArchived(entries)
        assertEquals(listOf("node_modules", ".env"), summary.shown.map { it.path })
        assertFalse(summary.hasMore)
    }

    @Test
    fun an_empty_list_shows_nothing() {
        val summary = summarizeNotArchived(emptyList())
        assertTrue(summary.shown.isEmpty())
        assertFalse(summary.hasMore)
    }
}
