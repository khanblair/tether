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
import app.tether.session.SessionMode
import app.tether.session.loads.SessionLoads
import app.tether.session.loads.SessionLoadsCard
import app.tether.session.sessionTitleText
import app.tether.storage.backup.RestoreBanner
import app.tether.storage.backup.restoreBannerText

/** Where Home sends the person. */
internal class HomeHandlers(
    val onOpenMenu: () -> Unit,
    val onOpenSearch: () -> Unit,
    val onOpenSession: (String) -> Unit,
    val onOpenSessions: () -> Unit,
    val onOpenAbout: () -> Unit,
)

/**
 * What Home does to start a session. [onSend] gets the project id, the first message (text and
 * images), and a callback to run when no session started, so Home can give the text back.
 */
internal class HomeStartActions(
    val onChooseProject: (String) -> Unit,
    val onOpenExecutors: () -> Unit,
    val onOpenProviders: () -> Unit,
    val onNewProject: (NewProjectChoice) -> Unit,
    val onSend: (String, FirstMessage, () -> Unit) -> Unit,
)

/** A message that did not start a session, handed back to the composer. [version] re-keys it. */
private data class GivenBack(
    val text: String,
    val version: Int,
)

/**
 * Home: the composer first. The body shows what needs the person, then what to continue, then what
 * a new session loads. The project chip and the executor chip sit above the composer, which is
 * the real session composer without the mode and model chips, which need a session. Its plus
 * button offers photos, camera, and files. [project] is the project a
 * new session starts in.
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
        if (target != null) {
            start.onSend(target.id, message) {
                givenBack = GivenBack(message.text, givenBack.version + 1)
            }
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
                onNewProject = { newProjectOpen = true },
                onDismissRestoreBanner = onDismissRestoreBanner,
                modifier = Modifier.weight(1f),
            )
            Column(modifier = Modifier.windowInsetsPadding(WindowInsets.navigationBars)) {
                StartChips(
                    project = project,
                    canChoose = state.projects.isNotEmpty(),
                    onChooseProject = { picking = true },
                    onOpenExecutors = start.onOpenExecutors,
                )
                key(givenBack.version) {
                    Composer(
                        modelLabel = "",
                        mode = SessionMode.ASK,
                        running = false,
                        onSend = { text -> sendFirst(project, FirstMessage(text)) },
                        onSendImages = { text, images ->
                            sendFirst(project, FirstMessage(text, images))
                        },
                        supportsImages = true,
                        onStop = {},
                        sendBlocked = project == null || !hasKey,
                        initialDraft = givenBack.text.ifEmpty { null },
                        sessionControls = false,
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
        },
    )
}

@Composable
private fun StartChips(
    project: ProjectSummary?,
    canChoose: Boolean,
    onChooseProject: () -> Unit,
    onOpenExecutors: () -> Unit,
) {
    Row(
        modifier = Modifier.padding(horizontal = TetherSpace.space3),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        TetherChip(
            label = project?.name ?: stringResource(R.string.home_chip_no_project),
            leadingIcon = TetherIcons.Folder,
            trailingChevron = canChoose,
            onClick = if (canChoose) onChooseProject else null,
            modifier = Modifier.weight(1f, fill = false),
        )
        project?.executor?.let { executor ->
            TetherChip(
                label = stringResource(executorLabel(executor)),
                leadingIcon = TetherIcons.Terminal,
                onClick = onOpenExecutors,
            )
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
    onNewProject: () -> Unit,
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
        missingItems(state, hasKey, start, onNewProject)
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

/** One block that says what is missing: a provider key first, then a project. */
private fun LazyListScope.missingItems(
    state: DashboardUiState,
    hasKey: Boolean,
    start: HomeStartActions,
    onNewProject: () -> Unit,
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
    if (state.projects.isEmpty()) {
        item {
            InlineBanner(
                text = stringResource(R.string.start_session_no_project),
                tone = BannerTone.Info,
                actionLabel = stringResource(R.string.home_new_project),
                onAction = onNewProject,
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
