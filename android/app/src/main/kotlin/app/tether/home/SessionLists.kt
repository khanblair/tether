package app.tether.home

import app.tether.design.components.SessionState

/** How many unpinned sessions the drawer lists before it points to the Sessions screen. */
const val DRAWER_RECENT_LIMIT = 20

/** How many unpinned sessions the drawer shows before Show more. */
const val DRAWER_RECENT_COLLAPSED = 8

/** What the drawer shows of the sessions: the pinned ones, then the newest others. */
data class DrawerSessions(
    val pinned: List<SessionSummary>,
    val recent: List<SessionSummary>,
    /** How many other sessions the Sessions screen lists that the drawer does not. */
    val hiddenCount: Int,
)

/** The pinned sessions and the [limit] newest others, each newest first. */
fun drawerSessions(
    sessions: List<SessionSummary>,
    limit: Int = DRAWER_RECENT_LIMIT,
): DrawerSessions {
    val newestFirst = sessions.sortedByDescending { it.updatedAt }
    val others = newestFirst.filterNot { it.pinned }
    return DrawerSessions(
        pinned = newestFirst.filter { it.pinned },
        recent = others.take(limit),
        hiddenCount = (others.size - limit).coerceAtLeast(0),
    )
}

/**
 * Whether the "See all sessions" row shows. It waits until Show more has opened the list, so the
 * two rows never compete. A list too short to collapse shows it at once.
 */
fun DrawerSessions.showsSeeAll(expanded: Boolean): Boolean =
    hiddenCount > 0 && (expanded || recent.size <= DRAWER_RECENT_COLLAPSED)

/** The scope the Sessions screen shows. Chats keeps only the sessions that are chats. */
enum class SessionsFilter { All, Pinned, Chats, Archived }

/** The groups of the Sessions screen. A session is in one group only. */
data class SessionGroups(
    /** Sessions that wait for approval, then sessions that failed, newest first in each part. */
    val needsYou: List<SessionSummary>,
    val running: List<SessionSummary>,
    val earlier: List<SessionSummary>,
) {
    val isEmpty: Boolean get() = needsYou.isEmpty() && running.isEmpty() && earlier.isEmpty()
}

/**
 * Splits [sessions] into the Sessions screen groups. A session stays when its title or project
 * name contains [query], ignoring case and spaces around the query. [filter] Pinned keeps only
 * pinned sessions, and Chats keeps only chats. Archived sessions are not groups: pass them as
 * [sessions] with the Archived filter, and they all go to Earlier.
 */
fun sessionGroups(
    sessions: List<SessionSummary>,
    query: String,
    filter: SessionsFilter = SessionsFilter.All,
): SessionGroups {
    val needle = query.trim()
    val kept =
        sessions
            .filter { filter != SessionsFilter.Pinned || it.pinned }
            .filter { filter != SessionsFilter.Chats || it.isChat }
            .filter { session ->
                needle.isEmpty() ||
                    session.title.contains(needle, ignoreCase = true) ||
                    session.projectName.contains(needle, ignoreCase = true)
            }.sortedByDescending { it.updatedAt }
    if (filter == SessionsFilter.Archived) return SessionGroups(emptyList(), emptyList(), kept)
    return SessionGroups(
        needsYou =
            kept.filter { it.state == SessionState.Waiting } +
                kept.filter { it.state == SessionState.Failed },
        running = kept.filter { it.state == SessionState.Running },
        earlier =
            kept.filter {
                it.state != SessionState.Waiting &&
                    it.state != SessionState.Failed &&
                    it.state != SessionState.Running
            },
    )
}
