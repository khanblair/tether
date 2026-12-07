package app.tether.search

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SearchPresentationTest {
    private fun row(
        key: String,
        group: SearchGroup,
    ) = SearchResult(key, group, key, SearchTarget.Screen("route"))

    private fun part(
        rows: Int = 0,
        loading: Boolean = false,
        failed: Boolean = false,
        group: SearchGroup = SearchGroup.Files,
    ) = GroupState(
        results = (1..rows).map { row("$group:$it", group) },
        loading = loading,
        failed = failed,
    )

    @Test
    fun a_typed_query_shows_results_even_when_recents_exist() {
        assertEquals(SearchBodyKind.Results, searchBodyKind("batt", listOf("old")))
    }

    @Test
    fun a_blank_query_shows_recents_when_there_are_some() {
        assertEquals(SearchBodyKind.Recents, searchBodyKind("  ", listOf("old")))
    }

    @Test
    fun a_blank_query_with_no_recents_shows_the_hint() {
        assertEquals(SearchBodyKind.Hint, searchBodyKind("", emptyList()))
    }

    @Test
    fun all_groups_are_visible_in_enum_order_when_no_project_is_picked() {
        assertEquals(SearchGroup.entries, visibleGroups(projectOnly = false))
    }

    @Test
    fun only_project_scoped_groups_are_visible_for_this_project() {
        assertEquals(
            listOf(SearchGroup.Sessions, SearchGroup.Files),
            visibleGroups(projectOnly = true),
        )
    }

    @Test
    fun nothing_found_when_a_search_ended_with_no_rows() {
        val state = GlobalSearchState(query = "x", searched = true)
        val empty =
            SearchSection(SearchGroup.Files, emptyList(), 0, loading = false, failed = false)
        assertTrue(nothingFound(state, listOf(empty)))
    }

    @Test
    fun nothing_found_is_false_while_a_search_has_not_ended() {
        val state = GlobalSearchState(query = "x", searched = false)
        assertFalse(nothingFound(state, emptyList()))
    }

    @Test
    fun nothing_found_is_false_when_any_section_has_a_row() {
        val state = GlobalSearchState(query = "x", searched = true)
        val rows = listOf(row("f", SearchGroup.Files))
        val section = SearchSection(SearchGroup.Files, rows, 0, loading = false, failed = false)
        assertFalse(nothingFound(state, listOf(section)))
    }

    @Test
    fun a_group_with_no_results_is_dimmed_after_a_query() {
        val state =
            GlobalSearchState(query = "x", groups = mapOf(SearchGroup.Files to part()))
        assertTrue(chipDimmed(state, SearchGroup.Files))
    }

    @Test
    fun a_group_with_results_is_not_dimmed() {
        val state =
            GlobalSearchState(query = "x", groups = mapOf(SearchGroup.Files to part(rows = 2)))
        assertFalse(chipDimmed(state, SearchGroup.Files))
    }

    @Test
    fun a_group_still_loading_or_failed_is_not_dimmed() {
        val loading = part(loading = true)
        val failed = part(failed = true)
        val stillSearching =
            GlobalSearchState(query = "x", groups = mapOf(SearchGroup.Files to loading))
        val broken = GlobalSearchState(query = "x", groups = mapOf(SearchGroup.Files to failed))
        assertFalse(chipDimmed(stillSearching, SearchGroup.Files))
        assertFalse(chipDimmed(broken, SearchGroup.Files))
    }

    @Test
    fun the_all_chip_and_a_blank_query_are_never_dimmed() {
        val typed = GlobalSearchState(query = "x", groups = mapOf(SearchGroup.Files to part()))
        val blank = GlobalSearchState(query = "", groups = mapOf(SearchGroup.Files to part()))
        assertFalse(chipDimmed(typed, null))
        assertFalse(chipDimmed(blank, SearchGroup.Files))
    }

    @Test
    fun a_group_that_has_not_started_is_not_dimmed() {
        val state = GlobalSearchState(query = "x")
        assertFalse(chipDimmed(state, SearchGroup.Files))
    }
}
