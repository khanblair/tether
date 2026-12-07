package app.tether.search

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val DEBOUNCE_MS = 300L
private const val SOURCE_LIMIT_MS = 4_000L
private const val SLOW_MS = 1_000L
private const val HALF_SLOW_MS = 500L
private const val SHORT_GAP_MS = 100L
private const val ONE_MS = 1L
private const val QUERY = "bat"
private const val OLD_QUERY = "bat"
private const val NEW_QUERY = "cat"
private const val ROUTE = "route"

/** A source that answers with [answer], and keeps every request it was asked. */
private class FakeSource(
    override val group: SearchGroup,
    private val answer: suspend (SearchRequest) -> List<SearchResult>,
) : SearchSource {
    val requests = mutableListOf<SearchRequest>()

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        requests += request
        return answer(request)
    }
}

/** An in-memory [RecentSearches], newest first, no duplicates in any letter case. */
private class FakeRecents(
    initial: List<String> = emptyList(),
) : RecentSearches {
    private val state = MutableStateFlow(initial)

    override val items: StateFlow<List<String>> = state

    override fun add(query: String) {
        state.value = listOf(query) + state.value.filterNot { it.equals(query, ignoreCase = true) }
    }

    override fun remove(query: String) {
        state.value = state.value.filterNot { it.equals(query, ignoreCase = true) }
    }

    override fun clear() {
        state.value = emptyList()
    }
}

private fun result(
    key: String,
    group: SearchGroup,
) = SearchResult(key, group, key, SearchTarget.Screen(ROUTE))

/** Answers with one result per key, after [afterMs]. */
private fun answers(
    group: SearchGroup,
    vararg keys: String,
    afterMs: Long = 0L,
) = FakeSource(group) { _ ->
    delay(afterMs)
    keys.map { result(it, group) }
}

private fun failing(group: SearchGroup) = FakeSource(group) { error("gateway is down") }

private fun stuck(group: SearchGroup) = FakeSource(group) { awaitCancellation() }

private fun GlobalSearchState.keysOf(group: SearchGroup): List<String> =
    groups[group]?.results?.map { it.key }.orEmpty()

@OptIn(ExperimentalCoroutinesApi::class)
class GlobalSearchViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun model(
        vararg sources: SearchSource,
        recents: RecentSearches = FakeRecents(),
        projectId: String? = null,
        initialQuery: String = "",
    ) = GlobalSearchViewModel(sources.toList(), recents, projectId, initialQuery)

    @Test
    fun blank_query_never_calls_a_source() =
        runTest(dispatcher) {
            val source = answers(SearchGroup.Files, "f1")
            val vm = model(source)
            vm.onQueryChange("   ")
            advanceUntilIdle()
            assertTrue(source.requests.isEmpty())
        }

    @Test
    fun blank_query_clears_the_results() =
        runTest(dispatcher) {
            val vm = model(answers(SearchGroup.Files, "f1"))
            vm.onQueryChange(QUERY)
            advanceUntilIdle()
            assertEquals(listOf("f1"), vm.state.value.keysOf(SearchGroup.Files))
            vm.onQueryChange("")
            assertTrue(
                vm.state.value.groups
                    .isEmpty(),
            )
            assertFalse(vm.state.value.searched)
        }

    @Test
    fun typing_waits_300_ms_before_searching() =
        runTest(dispatcher) {
            val source = answers(SearchGroup.Files, "f1")
            val vm = model(source)
            vm.onQueryChange(QUERY)
            advanceTimeBy(DEBOUNCE_MS - ONE_MS)
            runCurrent()
            assertTrue(source.requests.isEmpty())
            advanceTimeBy(ONE_MS)
            runCurrent()
            assertEquals(listOf(QUERY), source.requests.map { it.query })
        }

    @Test
    fun only_the_last_text_searches() =
        runTest(dispatcher) {
            val source = answers(SearchGroup.Files, "f1")
            val vm = model(source)
            vm.onQueryChange("a")
            advanceTimeBy(SHORT_GAP_MS)
            vm.onQueryChange("ab")
            advanceTimeBy(DEBOUNCE_MS)
            runCurrent()
            assertEquals(listOf("ab"), source.requests.map { it.query })
        }

    @Test
    fun results_of_two_sources_in_one_group_merge_without_duplicate_keys() =
        runTest(dispatcher) {
            val vm =
                model(
                    answers(SearchGroup.Sessions, "s1", "s2"),
                    answers(SearchGroup.Sessions, "s2", "s3"),
                    initialQuery = QUERY,
                )
            advanceUntilIdle()
            assertEquals(listOf("s1", "s2", "s3"), vm.state.value.keysOf(SearchGroup.Sessions))
        }

    @Test
    fun a_failing_source_marks_only_its_group_failed() =
        runTest(dispatcher) {
            val vm =
                model(
                    failing(SearchGroup.Sessions),
                    answers(SearchGroup.Files, "f1"),
                    initialQuery = QUERY,
                )
            advanceUntilIdle()
            val sessions =
                vm.state.value.groups
                    .getValue(SearchGroup.Sessions)
            assertTrue(sessions.failed)
            assertFalse(sessions.loading)
            assertTrue(sessions.results.isEmpty())
            val files =
                vm.state.value.groups
                    .getValue(SearchGroup.Files)
            assertFalse(files.failed)
            assertEquals(listOf("f1"), files.results.map { it.key })
        }

    @Test
    fun a_failing_source_keeps_the_results_of_its_group_sibling() =
        runTest(dispatcher) {
            val vm =
                model(
                    failing(SearchGroup.Sessions),
                    answers(SearchGroup.Sessions, "s1"),
                    initialQuery = QUERY,
                )
            advanceUntilIdle()
            assertEquals(listOf("s1"), vm.state.value.keysOf(SearchGroup.Sessions))
            assertTrue(
                vm.state.value.groups
                    .getValue(SearchGroup.Sessions)
                    .failed,
            )
        }

    @Test
    fun a_source_that_never_finishes_fails_after_four_seconds() =
        runTest(dispatcher) {
            val vm =
                model(
                    stuck(SearchGroup.Notes),
                    answers(SearchGroup.Files, "f1"),
                    initialQuery = QUERY,
                )
            advanceTimeBy(SOURCE_LIMIT_MS - ONE_MS)
            runCurrent()
            val notesBefore =
                vm.state.value.groups
                    .getValue(SearchGroup.Notes)
            assertTrue(notesBefore.loading)
            assertFalse(notesBefore.failed)
            assertEquals(listOf("f1"), vm.state.value.keysOf(SearchGroup.Files))
            advanceTimeBy(ONE_MS)
            runCurrent()
            val notes =
                vm.state.value.groups
                    .getValue(SearchGroup.Notes)
            assertTrue(notes.failed)
            assertFalse(notes.loading)
            assertEquals(listOf("f1"), vm.state.value.keysOf(SearchGroup.Files))
            assertTrue(vm.state.value.searched)
        }

    @Test
    fun groups_appear_as_each_source_answers() =
        runTest(dispatcher) {
            val vm =
                model(
                    answers(SearchGroup.Files, "f1"),
                    answers(SearchGroup.Sessions, "s1", afterMs = SLOW_MS),
                    initialQuery = QUERY,
                )
            advanceTimeBy(HALF_SLOW_MS)
            runCurrent()
            val early = vm.state.value
            assertEquals(listOf("f1"), early.keysOf(SearchGroup.Files))
            assertFalse(early.groups.getValue(SearchGroup.Files).loading)
            assertTrue(early.groups.getValue(SearchGroup.Sessions).loading)
            assertTrue(early.keysOf(SearchGroup.Sessions).isEmpty())
            assertFalse(early.searched)
            advanceUntilIdle()
            val late = vm.state.value
            assertEquals(listOf("s1"), late.keysOf(SearchGroup.Sessions))
            assertTrue(late.searched)
        }

    @Test
    fun this_project_scope_runs_only_project_scoped_groups_with_the_project() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val files = answers(SearchGroup.Files, "f1")
            val notes = answers(SearchGroup.Notes, "n1")
            val vm = model(sessions, files, notes, projectId = "p1", initialQuery = QUERY)
            advanceUntilIdle()
            assertEquals("p1", sessions.requests.single().projectId)
            assertEquals("p1", files.requests.single().projectId)
            assertTrue(notes.requests.isEmpty())
            assertEquals(setOf(SearchGroup.Sessions, SearchGroup.Files), vm.state.value.groups.keys)
        }

    @Test
    fun all_projects_scope_runs_every_group_and_passes_no_project() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val notes = answers(SearchGroup.Notes, "n1")
            val vm = model(sessions, notes, projectId = "p1", initialQuery = QUERY)
            advanceUntilIdle()
            vm.setScope(SearchScope.ALL_PROJECTS)
            advanceUntilIdle()
            assertEquals(SearchScope.ALL_PROJECTS, vm.state.value.scope)
            assertEquals(1, notes.requests.size)
            assertNull(notes.requests.last().projectId)
            assertNull(sessions.requests.last().projectId)
        }

    @Test
    fun set_scope_without_a_project_does_nothing() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val vm = model(sessions, initialQuery = QUERY)
            advanceUntilIdle()
            val before = sessions.requests.size
            vm.setScope(SearchScope.THIS_PROJECT)
            advanceUntilIdle()
            assertEquals(SearchScope.ALL_PROJECTS, vm.state.value.scope)
            assertEquals(before, sessions.requests.size)
        }

    @Test
    fun set_scope_clears_the_filter_and_reruns_the_search() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val notes = answers(SearchGroup.Notes, "n1")
            val vm = model(sessions, notes, projectId = "p1", initialQuery = QUERY)
            advanceUntilIdle()
            vm.setFilter(SearchGroup.Sessions)
            vm.setScope(SearchScope.ALL_PROJECTS)
            advanceUntilIdle()
            assertNull(vm.state.value.filter)
            assertNull(notes.requests.last().projectId)
            vm.setScope(SearchScope.THIS_PROJECT)
            advanceUntilIdle()
            assertEquals("p1", sessions.requests.last().projectId)
        }

    @Test
    fun set_filter_changes_the_filter_without_a_new_search() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val vm = model(sessions, initialQuery = QUERY)
            advanceUntilIdle()
            val before = sessions.requests.size
            vm.setFilter(SearchGroup.Sessions)
            assertEquals(SearchGroup.Sessions, vm.state.value.filter)
            assertEquals(before, sessions.requests.size)
        }

    @Test
    fun submit_saves_the_words_and_searches_at_once() =
        runTest(dispatcher) {
            val recents = FakeRecents()
            val sessions = answers(SearchGroup.Sessions, "s1")
            val vm = model(sessions, recents = recents)
            vm.onQueryChange(QUERY)
            vm.submit()
            advanceTimeBy(ONE_MS)
            runCurrent()
            assertEquals(listOf(QUERY), sessions.requests.map { it.query })
            assertEquals(listOf(QUERY), recents.items.value)
        }

    @Test
    fun result_opened_saves_the_words() =
        runTest(dispatcher) {
            val recents = FakeRecents()
            val vm = model(recents = recents)
            vm.onQueryChange(QUERY)
            vm.resultOpened()
            assertEquals(listOf(QUERY), recents.items.value)
        }

    @Test
    fun result_opened_with_a_blank_query_saves_nothing() =
        runTest(dispatcher) {
            val recents = FakeRecents()
            val vm = model(recents = recents)
            vm.resultOpened()
            assertTrue(recents.items.value.isEmpty())
        }

    @Test
    fun use_recent_sets_the_query_saves_it_and_searches() =
        runTest(dispatcher) {
            val recents = FakeRecents(listOf("other", "old"))
            val sessions = answers(SearchGroup.Sessions, "s1")
            val vm = model(sessions, recents = recents)
            vm.useRecent("old")
            advanceUntilIdle()
            assertEquals("old", vm.state.value.query)
            assertEquals(listOf("old"), sessions.requests.map { it.query })
            assertEquals(listOf("old", "other"), recents.items.value)
        }

    @Test
    fun remove_recent_and_clear_recents_update_the_state() =
        runTest(dispatcher) {
            val vm = model(recents = FakeRecents(listOf("a", "b")))
            advanceUntilIdle()
            assertEquals(listOf("a", "b"), vm.state.value.recents)
            vm.removeRecent("a")
            advanceUntilIdle()
            assertEquals(listOf("b"), vm.state.value.recents)
            vm.clearRecents()
            advanceUntilIdle()
            assertTrue(
                vm.state.value.recents
                    .isEmpty(),
            )
        }

    @Test
    fun an_initial_query_searches_at_once() =
        runTest(dispatcher) {
            val sessions = answers(SearchGroup.Sessions, "s1")
            val vm = model(sessions, initialQuery = QUERY)
            advanceTimeBy(ONE_MS)
            runCurrent()
            assertEquals(QUERY, vm.state.value.query)
            assertEquals(listOf(QUERY), sessions.requests.map { it.query })
        }

    @Test
    fun typing_again_cancels_the_earlier_search() =
        runTest(dispatcher) {
            val sessions =
                FakeSource(SearchGroup.Sessions) { request ->
                    if (request.query == OLD_QUERY) {
                        delay(SLOW_MS)
                        listOf(result("old", SearchGroup.Sessions))
                    } else {
                        listOf(result("new", SearchGroup.Sessions))
                    }
                }
            val vm = model(sessions)
            vm.onQueryChange(OLD_QUERY)
            advanceTimeBy(DEBOUNCE_MS)
            runCurrent()
            advanceTimeBy(SHORT_GAP_MS)
            vm.onQueryChange(NEW_QUERY)
            advanceUntilIdle()
            assertEquals(listOf("new"), vm.state.value.keysOf(SearchGroup.Sessions))
            assertEquals(listOf(OLD_QUERY, NEW_QUERY), sessions.requests.map { it.query })
        }
}
