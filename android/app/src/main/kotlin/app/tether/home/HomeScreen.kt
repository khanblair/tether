package app.tether.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.EllipsisVertical
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.AttentionIconButton
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.SectionTitle
import app.tether.design.components.SessionRow
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.session.Composer
import app.tether.session.FirstMessage
import app.tether.session.loads.SessionLoads
import app.tether.session.loads.SessionLoadsCard
import app.tether.session.sessionTitleText
import app.tether.storage.backup.RestoreBanner
import app.tether.storage.backup.restoreBannerText

/** Where Home sends the person. Each handler is a different place, so the list stays flat. */
@Suppress("LongParameterList")
internal class HomeHandlers(
    val onOpenMenu: () -> Unit,
    val onOpenHomeMenu: () -> Unit,
    val onOpenSearch: () -> Unit,
    val onOpenSession: (String) -> Unit,
    val onOpenSessions: () -> Unit,
    val onOpenAbout: () -> Unit,
)

/**
 * What Home does to start a session. [onChooseProject] gets the picked project id, or null to go
 * back to a chat. [onSend] gets the project id, or null for a chat, then the first message (text
 * and images), and a callback to run when nothing started, so Home can give the text back.
 */
internal class HomeStartActions(
    val onChooseProject: (String?) -> Unit,
    val onOpenExecutors: () -> Unit,
    val onOpenProviders: () -> Unit,
    val onNewProject: (NewProjectChoice) -> Unit,
    val onSend: (String?, FirstMessage, () -> Unit) -> Unit,
)

/** A message that did not start a session, handed back to the composer. [version] re-keys it. */
private data class GivenBack(
    val text: String,
    val version: Int,
)

/**
 * Home: the composer first. The composer starts a chat unless a project was chosen, in which case
 * it starts a project session in [project]. The body shows what needs the person, then what to
 * continue, then what a new session loads. Above the composer sit the start chip and, with a
 * project, the executor chip. The composer is the real session composer without the mode and
 * model chips, which need a session. Its plus button offers photos, camera, and files.
 */
@Composable
internal fun HomeScreen(
    state: DashboardUiState,
    attentionCount: Int,
    project: ProjectSummary?,
    loads: SessionLoads?,
    handlers: HomeHandlers,
    start: HomeStartActions,
    onDismissRestoreBanner: () -> Unit,
) {
    var picking by rememberSaveable { mutableStateOf(false) }
    var newProjectOpen by rememberSaveable { mutableStateOf(false) }
    var givenBack by remember { mutableStateOf(GivenBack("", 0)) }
    val hasKey = state.providers?.any { it.hasKey } != false
    val sendFirst: (ProjectSummary?, FirstMessage) -> Unit = { target, message ->
        start.onSend(target?.id, message) {
            givenBack = GivenBack(message.text, givenBack.version + 1)
        }
    }
    val startInProject: () -> Unit = {
        if (state.projects.isEmpty()) {
            newProjectOpen = true
        } else {
            picking = true
        }
    }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = { HomeTopBar(attentionCount, handlers) },
    ) { padding ->
        Column(modifier = Modifier.fillMaxSize().padding(padding)) {
            HomeBody(
                state = state,
                hasKey = hasKey,
                loads = loads,
                handlers = handlers,
                start = start,
                onDismissRestoreBanner = onDismissRestoreBanner,
                modifier = Modifier.weight(1f),
            )
            Column(modifier = Modifier.windowInsetsPadding(WindowInsets.navigationBars)) {
                StartChips(
                    project = project,
                    onChooseProject = { picking = true },
                    onStartInProject = startInProject,
                    onOpenExecutors = start.onOpenExecutors,
                )
                key(givenBack.version) {
                    Composer(
                        running = false,
                        onSend = { text -> sendFirst(project, FirstMessage(text)) },
                        onSendImages = { text, images ->
                            sendFirst(project, FirstMessage(text, images))
                        },
                        supportsImages = true,
                        onStop = {},
                        sendBlocked = !hasKey,
                        initialDraft = givenBack.text.ifEmpty { null },
                        inSession = false,
                        hintRes = if (project == null) R.string.composer_hint_chat else null,
                    )
                }
            }
        }
    }
    if (picking) {
        ProjectPickerSheet(
            projects = state.projects,
            selectedId = project?.id,
            onSelect = {
                picking = false
                start.onChooseProject(it)
            },
            onDismiss = { picking = false },
            showChat = true,
            onSelectChat = {
                picking = false
                start.onChooseProject(null)
            },
        )
    }
    if (newProjectOpen) {
        NewProjectSheet(
            onDismiss = { newProjectOpen = false },
            onChoose = { choice ->
                newProjectOpen = false
                start.onNewProject(choice)
            },
        )
    }
}

@Composable
private fun HomeTopBar(
    attentionCount: Int,
    handlers: HomeHandlers,
) {
    TetherTopBar(
        title = stringResource(R.string.about_app_name),
        navigationIcon = {
            AttentionIconButton(
                icon = TetherIcons.Menu,
                hasAttention = attentionCount > 0,
                contentDescription = menuDescription(attentionCount),
                onClick = handlers.onOpenMenu,
            )
        },
        actions = {
            TetherIconButton(
                icon = TetherIcons.Search,
                contentDescription = stringResource(R.string.home_search_messages),
                onClick = handlers.onOpenSearch,
            )
            TetherIconButton(
                icon = TetherIcons.EllipsisVertical,
                contentDescription = stringResource(R.string.home_more_action),
                onClick = handlers.onOpenHomeMenu,
            )
        },
    )
}

/**
 * The chip row above the composer. With no project (a chat) it offers "Start in a project", which
 * opens the picker, or New project when there are none. With a project it names the project, which
 * opens the picker, and shows the executor chip when the project has one.
 */
@Composable
private fun StartChips(
    project: ProjectSummary?,
    onChooseProject: () -> Unit,
    onStartInProject: () -> Unit,
    onOpenExecutors: () -> Unit,
) {
    Row(
        modifier = Modifier.padding(horizontal = TetherSpace.space3),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        if (project == null) {
            TetherChip(
                label = stringResource(R.string.home_chip_start_in_project),
                leadingIcon = TetherIcons.Folder,
                trailingChevron = true,
                onClick = onStartInProject,
            )
        } else {
            TetherChip(
                label = project.name,
                leadingIcon = TetherIcons.Folder,
                trailingChevron = true,
                onClick = onChooseProject,
                modifier = Modifier.weight(1f, fill = false),
            )
            project.executor?.let { executor ->
                TetherChip(
                    label = stringResource(executorLabel(executor)),
                    leadingIcon = TetherIcons.Terminal,
                    onClick = onOpenExecutors,
                )
            }
        }
    }
}

@Composable
private fun HomeBody(
    state: DashboardUiState,
    hasKey: Boolean,
    loads: SessionLoads?,
    handlers: HomeHandlers,
    start: HomeStartActions,
    onDismissRestoreBanner: () -> Unit,
    modifier: Modifier,
) {
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space4),
    ) {
        state.restoreBanner?.let { banner ->
            item { RestoreBannerRow(banner, onDismissRestoreBanner) }
        }
        missingItems(hasKey, start)
        if (state.attention.isNotEmpty() || state.running.isNotEmpty()) {
            item {
                NeedsCard(
                    state = state,
                    onOpenAttention = handlers.onOpenSessions,
                    onOpenSession = handlers.onOpenSession,
                    onOpenAbout = handlers.onOpenAbout,
                )
            }
        }
        continueItem(state, handlers)
        loads?.let { found -> item { SessionLoadsCard(found) } }
    }
}

/** What is missing: a provider key. A chat needs no project, so no project banner shows here. */
private fun LazyListScope.missingItems(
    hasKey: Boolean,
    start: HomeStartActions,
) {
    if (!hasKey) {
        item {
            InlineBanner(
                text = stringResource(R.string.project_home_no_key),
                tone = BannerTone.Info,
                actionLabel = stringResource(R.string.project_home_add_key),
                onAction = start.onOpenProviders,
            )
        }
    }
}

/** The latest session, unless the Needs you card already lists it. */
private fun LazyListScope.continueItem(
    state: DashboardUiState,
    handlers: HomeHandlers,
) {
    val last = state.lastSession ?: return
    val listed =
        last.id in state.running.map { it.id } ||
            state.attention.any {
                (it is AttentionItem.Approval && it.sessionId == last.id) ||
                    (it is AttentionItem.Failure && it.sessionId == last.id)
            }
    if (listed) return
    item {
        Column {
            SectionTitle(text = stringResource(R.string.home_continue_title))
            SessionRow(
                title = sessionTitleText(last.title),
                subtitle = sessionSubtitle(last, state.now),
                state = last.state,
                onClick = { handlers.onOpenSession(last.id) },
            )
        }
    }
}

@Composable
private fun RestoreBannerRow(
    banner: RestoreBanner,
    onDismiss: () -> Unit,
) {
    InlineBanner(
        text = restoreBannerLabel(banner),
        tone = restoreBannerTone(banner),
        actionLabel = stringResource(R.string.gaps_dismiss),
        onAction = onDismiss,
    )
}

private fun executorLabel(executor: ProjectExecutor): Int =
    when (executor) {
        ProjectExecutor.Sandbox -> R.string.project_home_sandbox
        ProjectExecutor.Ci -> R.string.project_home_ci
        ProjectExecutor.Linux -> R.string.project_home_linux
    }

private fun restoreBannerTone(banner: RestoreBanner): BannerTone =
    when (banner) {
        RestoreBanner.Finished -> BannerTone.Success
        is RestoreBanner.Failed -> BannerTone.Danger
    }

@Composable
private fun restoreBannerLabel(banner: RestoreBanner): String =
    when (banner) {
        RestoreBanner.Finished -> stringResource(R.string.gaps_backup_restored)
        is RestoreBanner.Failed -> restoreBannerText(banner)
    }
