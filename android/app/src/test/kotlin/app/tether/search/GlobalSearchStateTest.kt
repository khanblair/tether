package app.tether.search

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val MANY_ROWS = SECTION_PREVIEW + 2
private const val SESSION_ROWS = 3

class GlobalSearchStateTest {
    private fun result(
        key: String,
        group: SearchGroup,
    ) = SearchResult(key, group, key, SearchTarget.Screen("route"))

    private fun rows(
        group: SearchGroup,
        count: Int,
    ) = GroupState(results = (1..count).map { result("$group:$it", group) })

    private fun stateWith(
        group: SearchGroup,
        count: Int,
    ) = GlobalSearchState(groups = mapOf(group to rows(group, count)))

    @Test
    fun sections_follow_the_order_of_the_groups() {
        val state =
            GlobalSearchState(
                groups =
                    mapOf(
                        SearchGroup.Notes to rows(SearchGroup.Notes, 1),
                        SearchGroup.Sessions to rows(SearchGroup.Sessions, 1),
                        SearchGroup.Files to rows(SearchGroup.Files, 1),
                    ),
            )
        assertEquals(
            listOf(SearchGroup.Sessions, SearchGroup.Files, SearchGroup.Notes),
            state.sections().map { it.group },
        )
    }

    @Test
    fun an_empty_group_is_left_out() {
        val state = GlobalSearchState(groups = mapOf(SearchGroup.Sessions to GroupState()))
        assertTrue(state.sections().isEmpty())
    }

    @Test
    fun a_loading_empty_group_still_shows() {
        val state =
            GlobalSearchState(groups = mapOf(SearchGroup.Files to GroupState(loading = true)))
        val section = state.sections().single()
        assertEquals(SearchGroup.Files, section.group)
        assertTrue(section.loading)
        assertTrue(section.rows.isEmpty())
    }

    @Test
    fun a_failed_empty_group_still_shows() {
        val state =
            GlobalSearchState(groups = mapOf(SearchGroup.Notes to GroupState(failed = true)))
        val section = state.sections().single()
        assertTrue(section.failed)
        assertFalse(section.loading)
    }

    @Test
    fun a_group_shows_at_most_the_preview_rows_and_counts_the_rest() {
        val state = stateWith(SearchGroup.Sessions, MANY_ROWS)
        val section = state.sections().single()
        assertEquals(SECTION_PREVIEW, section.rows.size)
        assertEquals(MANY_ROWS - SECTION_PREVIEW, section.hiddenCount)
    }

    @Test
    fun a_group_with_exactly_the_preview_rows_hides_none() {
        val state =
            GlobalSearchState(
                groups = mapOf(SearchGroup.Sessions to rows(SearchGroup.Sessions, SECTION_PREVIEW)),
            )
        assertEquals(0, state.sections().single().hiddenCount)
    }

    @Test
    fun a_filter_shows_only_that_group_with_all_its_rows() {
        val state =
            GlobalSearchState(
                filter = SearchGroup.Sessions,
                groups =
                    mapOf(
                        SearchGroup.Sessions to rows(SearchGroup.Sessions, MANY_ROWS),
                        SearchGroup.Files to rows(SearchGroup.Files, 1),
                    ),
            )
        val section = state.sections().single()
        assertEquals(SearchGroup.Sessions, section.group)
        assertEquals(MANY_ROWS, section.rows.size)
        assertEquals(0, section.hiddenCount)
    }

    @Test
    fun a_filter_on_an_empty_group_shows_no_section() {
        val state =
            GlobalSearchState(
                filter = SearchGroup.Notes,
                groups = mapOf(SearchGroup.Sessions to rows(SearchGroup.Sessions, 1)),
            )
        assertTrue(state.sections().isEmpty())
    }

    @Test
    fun a_group_missing_from_the_map_is_left_out() {
        assertTrue(GlobalSearchState().sections().isEmpty())
    }

    @Test
    fun count_is_the_number_of_results_in_the_group() {
        val state =
            GlobalSearchState(
                groups = mapOf(SearchGroup.Sessions to rows(SearchGroup.Sessions, SESSION_ROWS)),
            )
        assertEquals(SESSION_ROWS, state.countOf(SearchGroup.Sessions))
    }

    @Test
    fun count_is_not_cut_to_the_preview() {
        val state = stateWith(SearchGroup.Sessions, MANY_ROWS)
        assertEquals(MANY_ROWS, state.countOf(SearchGroup.Sessions))
    }

    @Test
    fun count_of_a_missing_group_is_zero() {
        assertEquals(0, GlobalSearchState().countOf(SearchGroup.Schedules))
    }
}
