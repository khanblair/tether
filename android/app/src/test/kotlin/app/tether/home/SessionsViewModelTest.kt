package app.tether.home

import app.tether.design.components.SessionState
import app.tether.session.FakeSessionGateway
import app.tether.session.SessionFailure
import app.tether.session.SessionSettingsException
import app.tether.updates.ReleaseSummary
import app.tether.updates.UpdatesUiState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class SessionsViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private class FakeSessions(
        var active: List<SessionSummary>,
        var archived: List<SessionSummary> = emptyList(),
    ) : SessionsSource {
        override fun sessions(): List<SessionSummary> = active

        override fun archivedSessions(): List<SessionSummary> = archived
    }

    private fun session(
        id: String,
        state: SessionState = SessionState.Done,
        updatedAt: Long = 100L,
        pinned: Boolean = false,
        title: String = "Session $id",
    ) = SessionSummary(id, title, "tether", state, updatedAt, pinned = pinned)

    private val release = ReleaseSummary("0.0.4", notes = "", publishedAt = "", apkSizeBytes = 0L)

    private fun updates(withRelease: Boolean = false) =
        MutableStateFlow(
            UpdatesUiState(
                currentVersion = "0.0.3",
                installsInApp = true,
                release = if (withRelease) release else null,
                knownNewerVersion = null,
            ),
        )

    private class Harness(
        val model: SessionsViewModel,
        val gateway: FakeSessionGateway,
        val source: FakeSessions,
        val changed: () -> Int,
    )

    private fun harness(
        active: List<SessionSummary>,
        archived: List<SessionSummary> = emptyList(),
        withUpdate: Boolean = false,
    ): Harness {
        val source = FakeSessions(active, archived)
        val gateway = FakeSessionGateway()
        var changes = 0
        val model =
            SessionsViewModel(
                source = source,
                actions = gateway,
                updates = updates(withUpdate),
                clock = { 42L },
                onChanged = { changes++ },
                io = dispatcher,
            )
        dispatcher.scheduler.advanceUntilIdle()
        return Harness(model, gateway, source) { changes }
    }

    @Test
    fun the_list_is_loading_until_the_first_read_finishes() {
        val model =
            SessionsViewModel(
                FakeSessions(listOf(session("a"))),
                FakeSessionGateway(),
                updates(),
                clock = { 42L },
                io = dispatcher,
            )
        assertTrue(model.state.value.loading)
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(model.state.value.loading)
        assertEquals(1, model.state.value.totalCount)
    }

    @Test
    fun sessions_fall_into_their_groups() {
        val h =
            harness(
                listOf(
                    session("wait", SessionState.Waiting),
                    session("run", SessionState.Running),
                    session("old"),
                ),
            )
        val groups = h.model.state.value.groups
        assertEquals(listOf("wait"), groups.needsYou.map { it.id })
        assertEquals(listOf("run"), groups.running.map { it.id })
        assertEquals(listOf("old"), groups.earlier.map { it.id })
    }

    @Test
    fun the_query_filters_and_closing_search_clears_it() {
        val h =
            harness(listOf(session("a", title = "Fix login"), session("b", title = "Add events")))
        h.model.setSearching(true)
        h.model.onQueryChange("login")
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals(
            listOf("a"),
            h.model.state.value.groups.earlier
                .map { it.id },
        )

        h.model.setSearching(false)
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals("", h.model.state.value.query)
        assertEquals(2, h.model.state.value.groups.earlier.size)
    }

    @Test
    fun the_archived_filter_lists_the_archived_sessions() {
        val h = harness(listOf(session("a")), archived = listOf(session("z")))
        h.model.setFilter(SessionsFilter.Archived)
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals(
            listOf("z"),
            h.model.state.value.groups.earlier
                .map { it.id },
        )
    }

    @Test
    fun selection_toggles_rows_and_clears() {
        val h = harness(listOf(session("a"), session("b")))
        h.model.toggleSelected("a")
        h.model.toggleSelected("b")
        dispatcher.scheduler.advanceUntilIdle()
        assertTrue(h.model.state.value.selecting)
        assertEquals(setOf("a", "b"), h.model.state.value.selected)

        h.model.toggleSelected("a")
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals(setOf("b"), h.model.state.value.selected)

        h.model.clearSelection()
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(h.model.state.value.selecting)
    }

    @Test
    fun changing_the_filter_clears_the_selection() {
        val h = harness(listOf(session("a")))
        h.model.toggleSelected("a")
        h.model.setFilter(SessionsFilter.Pinned)
        dispatcher.scheduler.advanceUntilIdle()
        assertTrue(
            h.model.state.value.selected
                .isEmpty(),
        )
    }

    @Test
    fun pinning_the_selection_pins_each_row_then_reads_again_and_tells_the_drawer() {
        val h = harness(listOf(session("a"), session("b"), session("c")))
        h.model.toggleSelected("a")
        h.model.toggleSelected("c")
        dispatcher.scheduler.advanceUntilIdle()

        h.model.pinSelected(true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf("a" to true, "c" to true), h.gateway.pinCalls)
        assertFalse(h.model.state.value.selecting)
        assertEquals(1, h.changed())
    }

    @Test
    fun archiving_the_selection_archives_each_row() {
        val h = harness(listOf(session("a"), session("b")))
        h.model.toggleSelected("b")
        dispatcher.scheduler.advanceUntilIdle()

        h.model.archiveSelected(true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf("b" to true), h.gateway.archiveCalls)
    }

    @Test
    fun a_refused_pin_shows_a_failure_until_it_is_dismissed() {
        val h = harness(listOf(session("a")))
        h.gateway.failNext = SessionSettingsException(SessionFailure.UNAVAILABLE)

        h.model.pin("a", true)
        dispatcher.scheduler.advanceUntilIdle()
        assertTrue(h.model.state.value.failed)

        h.model.dismissFailure()
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(h.model.state.value.failed)
    }

    @Test
    fun a_selected_session_that_is_gone_after_a_read_leaves_the_selection() {
        val h = harness(listOf(session("a"), session("b")))
        h.model.toggleSelected("a")
        h.model.toggleSelected("b")
        dispatcher.scheduler.advanceUntilIdle()

        h.source.active = listOf(session("b"))
        h.model.refresh()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(setOf("b"), h.model.state.value.selected)
    }

    @Test
    fun the_update_row_shows_only_in_the_unfiltered_list() {
        val h = harness(listOf(session("a")), withUpdate = true)
        assertNotNull(h.model.state.value.update)

        h.model.onQueryChange("a")
        dispatcher.scheduler.advanceUntilIdle()
        assertNull(h.model.state.value.update)

        h.model.onQueryChange("")
        h.model.setFilter(SessionsFilter.Pinned)
        dispatcher.scheduler.advanceUntilIdle()
        assertNull(h.model.state.value.update)
    }

    @Test
    fun the_chats_filter_exposes_only_chats() {
        val chat =
            SessionSummary(
                id = "chat",
                title = "Ideas",
                projectName = "Chat",
                state = SessionState.Done,
                updatedAt = 200L,
                isChat = true,
            )
        val h = harness(listOf(session("a"), chat))
        assertEquals(2, h.model.state.value.totalCount)

        h.model.setFilter(SessionsFilter.Chats)
        dispatcher.scheduler.advanceUntilIdle()
        val state = h.model.state.value
        assertEquals(SessionsFilter.Chats, state.filter)
        assertEquals(listOf("chat"), state.groups.earlier.map { it.id })
        // The total counts the sessions the list holds, not only the ones the filter shows.
        assertEquals(2, state.totalCount)
    }

    @Test
    fun a_batch_action_changes_only_the_rows_that_show() {
        val h =
            harness(
                listOf(
                    session("a", title = "Fix login"),
                    session("b", title = "Add events"),
                    session("c", title = "Fix cache"),
                ),
            )
        h.model.toggleSelected("a")
        h.model.toggleSelected("b")
        h.model.toggleSelected("c")
        h.model.onQueryChange("fix")
        dispatcher.scheduler.advanceUntilIdle()
        assertEquals(setOf("a", "c"), h.model.state.value.selected)
        assertEquals(2, h.model.state.value.selectedSessions.size)

        h.model.archiveSelected(true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf("a" to true, "c" to true), h.gateway.archiveCalls)
    }

    @Test
    fun a_batch_goes_on_after_one_row_fails_and_reports_the_failure() {
        val h = harness(listOf(session("a"), session("b"), session("c")))
        h.model.toggleSelected("a")
        h.model.toggleSelected("b")
        h.model.toggleSelected("c")
        dispatcher.scheduler.advanceUntilIdle()
        h.gateway.failNext = SessionSettingsException(SessionFailure.UNAVAILABLE)

        h.model.archiveSelected(true)
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf("b" to true, "c" to true), h.gateway.archiveCalls)
        assertTrue(h.model.state.value.failed)
    }

    @Test
    fun the_newest_refresh_wins() {
        val h = harness(listOf(session("old")))
        h.source.active = listOf(session("first"))
        h.model.refresh()
        h.source.active = listOf(session("second"))
        h.model.refresh()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(
            listOf("second"),
            h.model.state.value.groups.earlier
                .map { it.id },
        )
    }
}
