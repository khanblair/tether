package app.tether.home

import app.tether.design.components.SessionState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SessionListsTest {
    private fun session(
        id: String,
        updatedAt: Long,
        state: SessionState = SessionState.Done,
        pinned: Boolean = false,
        title: String = "Session $id",
        project: String = "tether",
    ) = SessionSummary(id, title, project, state, updatedAt, pinned = pinned)

    private fun ids(rows: List<SessionSummary>) = rows.map { it.id }

    @Test
    fun the_drawer_lists_pinned_sessions_apart_from_the_recent_ones() {
        val lists =
            drawerSessions(
                listOf(
                    session("a", 100, pinned = true),
                    session("b", 300),
                    session("c", 200, pinned = true),
                    session("d", 400),
                ),
            )
        assertEquals(listOf("c", "a"), ids(lists.pinned))
        assertEquals(listOf("d", "b"), ids(lists.recent))
        assertEquals(0, lists.hiddenCount)
    }

    @Test
    fun the_drawer_keeps_the_newest_sessions_and_counts_the_rest() {
        val sessions = (1..5).map { session("s$it", updatedAt = it * 10L) }
        val lists = drawerSessions(sessions, limit = 3)
        assertEquals(listOf("s5", "s4", "s3"), ids(lists.recent))
        assertEquals(2, lists.hiddenCount)
    }

    @Test
    fun see_all_waits_for_show_more_when_the_list_is_long() {
        val sessions = (1..DRAWER_RECENT_LIMIT + 5).map { session("s$it", it * 10L) }
        val lists = drawerSessions(sessions)

        assertEquals(DRAWER_RECENT_LIMIT, lists.recent.size)
        assertEquals(false, lists.showsSeeAll(expanded = false))
        assertEquals(true, lists.showsSeeAll(expanded = true))
    }

    @Test
    fun see_all_shows_at_once_when_the_list_is_too_short_to_collapse() {
        val sessions = (1..DRAWER_RECENT_COLLAPSED).map { session("s$it", it * 10L) }
        val lists = drawerSessions(sessions, limit = DRAWER_RECENT_COLLAPSED - 2)

        assertEquals(true, lists.hiddenCount > 0)
        assertEquals(true, lists.showsSeeAll(expanded = false))
    }

    @Test
    fun see_all_never_shows_when_nothing_is_left_out() {
        val lists = drawerSessions((1..3).map { session("s$it", it * 10L) })

        assertEquals(false, lists.showsSeeAll(expanded = true))
    }

    @Test
    fun a_pinned_session_never_counts_against_the_limit() {
        val sessions =
            listOf(session("p", 1, pinned = true)) + (1..3).map { session("s$it", it * 10L) }
        val lists = drawerSessions(sessions, limit = 3)
        assertEquals(listOf("p"), ids(lists.pinned))
        assertEquals(3, lists.recent.size)
        assertEquals(0, lists.hiddenCount)
    }

    @Test
    fun waiting_sessions_come_before_failed_ones_in_needs_you() {
        val groups =
            sessionGroups(
                listOf(
                    session("failed", 300, SessionState.Failed),
                    session("waiting", 100, SessionState.Waiting),
                    session("failed-old", 50, SessionState.Failed),
                ),
                query = "",
            )
        assertEquals(listOf("waiting", "failed", "failed-old"), ids(groups.needsYou))
        assertTrue(groups.running.isEmpty())
        assertTrue(groups.earlier.isEmpty())
    }

    @Test
    fun running_and_other_sessions_fall_in_their_own_groups() {
        val groups =
            sessionGroups(
                listOf(
                    session("run", 200, SessionState.Running),
                    session("idle", 100, SessionState.Idle),
                    session("done", 300, SessionState.Done),
                ),
                query = "",
            )
        assertEquals(listOf("run"), ids(groups.running))
        assertEquals(listOf("done", "idle"), ids(groups.earlier))
        assertTrue(groups.needsYou.isEmpty())
    }

    @Test
    fun the_query_matches_a_title_or_a_project_ignoring_case_and_spaces() {
        val sessions =
            listOf(
                session("a", 1, title = "Fix login timeout", project = "acme-api"),
                session("b", 2, title = "Add events", project = "tether"),
            )
        assertEquals(listOf("a"), ids(sessionGroups(sessions, "  LOGIN ").earlier))
        assertEquals(listOf("b"), ids(sessionGroups(sessions, "TETHER").earlier))
        assertTrue(sessionGroups(sessions, "zzz").isEmpty)
    }

    @Test
    fun the_pinned_filter_keeps_only_pinned_sessions() {
        val groups =
            sessionGroups(
                listOf(
                    session("a", 1, pinned = true, state = SessionState.Running),
                    session("b", 2),
                ),
                query = "",
                filter = SessionsFilter.Pinned,
            )
        assertEquals(listOf("a"), ids(groups.running))
        assertTrue(groups.earlier.isEmpty())
    }

    @Test
    fun the_archived_filter_puts_every_session_in_earlier() {
        val groups =
            sessionGroups(
                listOf(
                    session("a", 1, SessionState.Failed),
                    session("b", 2, SessionState.Done),
                ),
                query = "",
                filter = SessionsFilter.Archived,
            )
        assertEquals(listOf("b", "a"), ids(groups.earlier))
        assertTrue(groups.needsYou.isEmpty())
    }

    private fun chat(
        id: String,
        updatedAt: Long,
        pinned: Boolean = false,
    ) = SessionSummary(
        id = id,
        title = "Chat $id",
        projectName = "Chat",
        state = SessionState.Done,
        updatedAt = updatedAt,
        projectId = null,
        pinned = pinned,
        isChat = true,
    )

    @Test
    fun the_chats_filter_keeps_only_chats() {
        val groups =
            sessionGroups(
                listOf(
                    chat("c", 3),
                    session("p", 2),
                    chat("d", 1, pinned = true),
                ),
                query = "",
                filter = SessionsFilter.Chats,
            )
        assertEquals(listOf("c", "d"), ids(groups.earlier))
        assertTrue(groups.needsYou.isEmpty())
        assertTrue(groups.running.isEmpty())
    }

    @Test
    fun the_all_filter_keeps_chats_and_project_sessions() {
        val groups =
            sessionGroups(
                listOf(chat("c", 3), session("p", 2)),
                query = "",
                filter = SessionsFilter.All,
            )
        assertEquals(listOf("c", "p"), ids(groups.earlier))
    }

    @Test
    fun a_pinned_chat_shows_under_the_pinned_filter() {
        val groups =
            sessionGroups(
                listOf(chat("c", 3, pinned = true), chat("d", 2), session("p", 1)),
                query = "",
                filter = SessionsFilter.Pinned,
            )
        assertEquals(listOf("c"), ids(groups.earlier))
    }

    @Test
    fun the_chats_filter_with_no_chats_is_empty() {
        val groups =
            sessionGroups(
                listOf(session("p", 1)),
                query = "",
                filter = SessionsFilter.Chats,
            )
        assertTrue(groups.isEmpty)
    }
}
