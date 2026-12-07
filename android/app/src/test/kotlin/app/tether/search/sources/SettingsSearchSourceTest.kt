package app.tether.search.sources

import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.SettingsEntry
import app.tether.search.StringLookup
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val ROUTE_BATTERY = "settings/battery"
private const val MANY_ROWS = SearchSource.MAX_PER_SOURCE + 10
private const val THREE_ROWS = 3

/** Fake string resources: each text gets a new id, and the lookup reads them back. */
private class Strings {
    private val texts = mutableMapOf<Int, String>()

    val lookup = StringLookup { id -> texts.getValue(id) }

    fun add(text: String): Int {
        val id = texts.size + 1
        texts[id] = text
        return id
    }

    fun entry(
        title: String,
        section: String,
        words: String? = null,
        route: String = ROUTE_BATTERY,
    ) = SettingsEntry(add(title), route, add(section), words?.let { add(it) })
}

private fun sourceOf(
    strings: Strings,
    vararg entries: SettingsEntry,
) = SettingsSearchSource(entries.toList(), strings.lookup) { section -> "Settings > $section" }

class SettingsSearchSourceTest {
    @Test
    fun a_title_match_finds_the_row() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            val results = source.search(SearchRequest("battery"))
            assertEquals(listOf("Battery saver"), results.map { it.title })
        }

    @Test
    fun a_section_match_finds_the_row() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            val results = source.search(SearchRequest("power"))
            assertEquals(listOf("Battery saver"), results.map { it.title })
        }

    @Test
    fun an_extra_word_match_finds_the_row() =
        runTest {
            val strings = Strings()
            val entry = strings.entry("Dark mode", "Display", words = "theme light")
            val results = sourceOf(strings, entry).search(SearchRequest("theme"))
            assertEquals(listOf("Dark mode"), results.map { it.title })
        }

    @Test
    fun all_words_must_match() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            assertTrue(source.search(SearchRequest("battery wifi")).isEmpty())
        }

    @Test
    fun a_title_that_starts_with_the_first_word_comes_first() =
        runTest {
            val strings = Strings()
            val source =
                sourceOf(
                    strings,
                    strings.entry("Saver battery", "Power"),
                    strings.entry("Battery saver", "Power"),
                )
            val results = source.search(SearchRequest("battery"))
            assertEquals(listOf("Battery saver", "Saver battery"), results.map { it.title })
        }

    @Test
    fun the_label_is_the_path_of_the_section() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            val results = source.search(SearchRequest("battery"))
            assertEquals("Settings > Power", results.single().label)
        }

    @Test
    fun the_target_is_the_screen_route_in_the_settings_group() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            val result = source.search(SearchRequest("battery")).single()
            assertEquals(SearchTarget.Screen(ROUTE_BATTERY), result.target)
            assertEquals(SearchGroup.Settings, result.group)
        }

    @Test
    fun keys_are_unique() =
        runTest {
            val strings = Strings()
            val entries = List(THREE_ROWS) { strings.entry("Setting row", "Display") }
            val results = sourceOf(strings, *entries.toTypedArray()).search(SearchRequest("row"))
            assertEquals(THREE_ROWS, results.size)
            assertEquals(THREE_ROWS, results.map { it.key }.toSet().size)
        }

    @Test
    fun at_most_thirty_rows_are_returned() =
        runTest {
            val strings = Strings()
            val entries = List(MANY_ROWS) { strings.entry("Setting row", "Display") }
            val results = sourceOf(strings, *entries.toTypedArray()).search(SearchRequest("row"))
            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test
    fun matching_ignores_letter_case() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            assertEquals(1, source.search(SearchRequest("BATTERY")).size)
        }

    @Test
    fun no_match_gives_an_empty_list() =
        runTest {
            val strings = Strings()
            val source = sourceOf(strings, strings.entry("Battery saver", "Power"))
            assertTrue(source.search(SearchRequest("wifi")).isEmpty())
        }
}
