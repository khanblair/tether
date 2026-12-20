package app.tether.home

import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.core.generated.DrawerVisibilityView
import app.tether.design.Clock
import app.tether.design.Pencil
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.DrawerItem
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.components.SessionRow
import app.tether.design.components.ShowMoreRow
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.design.components.hiddenBeyond
import app.tether.design.components.limitedTo
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.drawer.DrawerEditSheet
import app.tether.drawer.DrawerPreferences
import app.tether.nav.Route
import app.tether.session.sessionTitleText

/** A top-level destination in the drawer. */
private data class Destination(
    val route: Route,
    @StringRes val label: Int,
    val icon: ImageVector,
)

private val DESTINATIONS =
    listOf(
        Destination(Route.Projects, R.string.drawer_projects, TetherIcons.Folder),
        Destination(Route.Runs, R.string.drawer_runs, TetherIcons.Terminal),
        Destination(Route.Cost, R.string.drawer_usage, TetherIcons.ChartColumn),
        Destination(Route.Artifacts, R.string.drawer_artifacts, TetherIcons.FileText),
        Destination(Route.Schedules, R.string.drawer_schedules, TetherIcons.Clock),
    )

/** Where the drawer's destinations and its bottom row lead. */
class DrawerLinks(
    val onOpenHome: () -> Unit,
    val onDestination: (Route) -> Unit,
    val onOpenSettings: () -> Unit,
    val onOpenSkills: () -> Unit,
    val onOpenSearch: () -> Unit,
)

/** What the drawer does with a session row and the New chat button. */
class DrawerSessionActions(
    val onOpenSession: (String) -> Unit,
    val onRenameSession: (SessionSummary) -> Unit,
    val onNewSession: () -> Unit,
)

/**
 * The navigation drawer: the name that opens Home with a pencil beside it, the top-level
 * destinations, the pinned and recent sessions, and one bottom row with Settings, Search, and New
 * session. The pencil opens a sheet ([DrawerEditSheet]) that edits what the drawer shows through
 * [preferences]. The Recents heading always shows while sessions are on, with a line when there
 * are none. The Sessions destination carries the count of sessions that need the user. [now] is
 * the time the relative times are taken from.
 */
@Composable
fun HomeDrawer(
    sessions: List<SessionSummary>,
    currentRoute: String?,
    attentionCount: Int,
    visibility: DrawerVisibilityView,
    now: Long,
    links: DrawerLinks,
    actions: DrawerSessionActions,
    preferences: DrawerPreferences,
) {
    var editing by rememberSaveable { mutableStateOf(false) }
    ModalDrawerSheet(
        modifier = Modifier.width(TetherSize.paneList),
        drawerContainerColor = TetherTheme.colors.surface,
        drawerContentColor = TetherTheme.colors.text,
    ) {
        // The footer pads the navigation bar itself, so only the keyboard space above it is added.
        Column(
            modifier =
                Modifier
                    .fillMaxSize()
                    .windowInsetsPadding(WindowInsets.ime.exclude(WindowInsets.navigationBars)),
        ) {
            DrawerHeader(onOpenHome = links.onOpenHome, onEdit = { editing = true })
            DrawerList(
                sessions = sessions,
                currentRoute = currentRoute,
                attentionCount = attentionCount,
                visibility = visibility,
                now = now,
                links = links,
                actions = actions,
                modifier = Modifier.weight(1f),
            )
            DrawerFooter(
                onOpenSettings = links.onOpenSettings,
                onOpenSearch = links.onOpenSearch,
                onNewSession = actions.onNewSession,
            )
        }
    }
    if (editing) DrawerEditSheet(preferences = preferences, onDismiss = { editing = false })
}

@Composable
private fun DrawerHeader(
    onOpenHome: () -> Unit,
    onEdit: () -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.statusBars)
                .padding(start = TetherSpace.space4, end = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier =
                Modifier
                    .weight(1f)
                    .clickable(
                        role = Role.Button,
                        onClickLabel = stringResource(R.string.drawer_home_action),
                        onClick = onOpenHome,
                    ).padding(vertical = TetherSpace.space3),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Image(
                painter = painterResource(R.drawable.ic_launcher_monochrome),
                contentDescription = null,
                modifier = Modifier.width(TetherSize.icon),
                colorFilter = ColorFilter.tint(TetherTheme.colors.text),
            )
            Spacer(Modifier.width(TetherSpace.space2))
            Text(
                text = stringResource(R.string.about_app_name),
                style = MaterialTheme.typography.titleMedium,
                color = TetherTheme.colors.text,
            )
        }
        TetherIconButton(
            icon = TetherIcons.Pencil,
            contentDescription = stringResource(R.string.drawer_edit),
            onClick = onEdit,
        )
    }
}

@Composable
private fun DrawerList(
    sessions: List<SessionSummary>,
    currentRoute: String?,
    attentionCount: Int,
    visibility: DrawerVisibilityView,
    now: Long,
    links: DrawerLinks,
    actions: DrawerSessionActions,
    modifier: Modifier,
) {
    val lists = remember(sessions) { drawerSessions(sessions) }
    var pinnedOpen by rememberSaveable { mutableStateOf(true) }
    var recentsOpen by rememberSaveable { mutableStateOf(false) }
    LazyColumn(modifier = modifier.fillMaxWidth()) {
        destinationItems(currentRoute, visibility, links)
        item {
            HorizontalDivider(
                modifier = Modifier.padding(vertical = TetherSpace.space2),
                thickness = TetherBorder.hairline,
                color = TetherTheme.colors.line,
            )
        }
        if (visibility.sessions) {
            pinnedItems(lists.pinned, pinnedOpen, { pinnedOpen = !pinnedOpen }, now, actions)
        }
        // The one way into the Sessions screen, so it stays when the lists below are hidden.
        sessionsHeader(if (visibility.attention) attentionCount else 0) {
            links.onDestination(Route.Sessions)
        }
        if (visibility.sessions) {
            val recentsToggle = ListToggle(recentsOpen) { recentsOpen = !recentsOpen }
            recentItems(lists, recentsToggle, now, links, actions)
        }
    }
}

private fun LazyListScope.destinationItems(
    currentRoute: String?,
    visibility: DrawerVisibilityView,
    links: DrawerLinks,
) {
    items(DESTINATIONS.filter { it.visible(visibility) }, key = { it.route.path }) { destination ->
        DrawerItem(
            label = stringResource(destination.label),
            icon = destination.icon,
            selected = currentRoute == destination.route.path,
            onClick = { links.onDestination(destination.route) },
        )
    }
    if (visibility.skills) {
        item(key = "skills") {
            DrawerItem(
                label = stringResource(R.string.drawer_skills),
                icon = TetherIcons.Brain,
                selected = false,
                onClick = links.onOpenSkills,
            )
        }
    }
}

private fun LazyListScope.pinnedItems(
    pinned: List<SessionSummary>,
    open: Boolean,
    onToggle: () -> Unit,
    now: Long,
    actions: DrawerSessionActions,
) {
    if (pinned.isEmpty()) return
    item(key = "pinned-title") { PinnedHeader(open = open, onToggle = onToggle) }
    if (open) {
        items(pinned, key = { "pinned-${it.id}" }) { session ->
            DrawerSessionRow(session, now, actions)
        }
    }
}

/** Whether a collapsible list is open, and how to flip it. */
private class ListToggle(
    val open: Boolean,
    val onToggle: () -> Unit,
)

private fun LazyListScope.recentItems(
    lists: DrawerSessions,
    toggle: ListToggle,
    now: Long,
    links: DrawerLinks,
    actions: DrawerSessionActions,
) {
    if (lists.recent.isEmpty()) {
        item(key = "recents-empty") {
            Text(
                text = stringResource(R.string.drawer_recents_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
                modifier =
                    Modifier.padding(
                        horizontal = TetherSpace.space4,
                        vertical = TetherSpace.space2,
                    ),
            )
        }
    }
    val shown = lists.recent.limitedTo(DRAWER_RECENT_COLLAPSED, toggle.open)
    items(shown, key = { "recent-${it.id}" }) { session ->
        DrawerSessionRow(session, now, actions)
    }
    val collapsedHidden = lists.recent.hiddenBeyond(DRAWER_RECENT_COLLAPSED)
    if (collapsedHidden > 0) {
        item(key = "show-more") {
            ShowMoreRow(
                label = showMoreLabel(toggle.open, collapsedHidden),
                expanded = toggle.open,
                onClick = toggle.onToggle,
            )
        }
    }
    if (lists.showsSeeAll(toggle.open)) {
        item(key = "see-all") {
            ListRow(
                title =
                    pluralStringResource(
                        R.plurals.drawer_see_all_more,
                        lists.hiddenCount,
                        lists.hiddenCount,
                    ),
                onClick = { links.onDestination(Route.Sessions) },
            )
        }
    }
}

@Composable
private fun PinnedHeader(
    open: Boolean,
    onToggle: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            SectionTitle(text = stringResource(R.string.drawer_pinned))
        }
        TetherIconButton(
            icon = if (open) TetherIcons.ChevronUp else TetherIcons.ChevronDown,
            contentDescription =
                stringResource(
                    if (open) R.string.drawer_pinned_collapse else R.string.drawer_pinned_expand,
                ),
            onClick = onToggle,
        )
    }
}

@Composable
private fun DrawerSessionRow(
    session: SessionSummary,
    now: Long,
    actions: DrawerSessionActions,
) {
    SessionRow(
        title = sessionTitleText(session.title),
        subtitle = sessionSubtitle(session, now),
        state = session.state,
        onClick = { actions.onOpenSession(session.id) },
        onLongClick = { actions.onRenameSession(session) },
    )
}

private fun Destination.visible(visibility: DrawerVisibilityView): Boolean =
    when (route) {
        Route.Projects -> visibility.projects
        Route.Cost -> visibility.cost
        Route.Runs -> visibility.runs
        Route.Artifacts -> visibility.artifacts
        Route.Schedules -> visibility.schedules
        else -> true
    }

/**
 * The Sessions header: the one way into the Sessions screen. It shows how many sessions need the
 * person, when any do, and a chevron that says it opens a screen.
 */
private fun LazyListScope.sessionsHeader(
    attentionCount: Int,
    onOpen: () -> Unit,
) {
    item(key = "sessions-header") {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TetherSize.touchMin)
                    .clickable(role = Role.Button, onClick = onOpen)
                    .semantics(mergeDescendants = true) {}
                    .padding(end = TetherSpace.space4),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SectionTitle(
                text = stringResource(R.string.drawer_sessions_destination),
                modifier = Modifier.weight(1f),
            )
            if (attentionCount > 0) {
                Text(
                    text = attentionCount.toString(),
                    style = MaterialTheme.typography.labelMedium,
                    color = TetherTheme.colors.text2,
                )
                Spacer(Modifier.width(TetherSpace.space2))
            }
            TetherIcon(
                icon = TetherIcons.ChevronRight,
                contentDescription = null,
                tint = TetherTheme.colors.text3,
            )
        }
    }
}
