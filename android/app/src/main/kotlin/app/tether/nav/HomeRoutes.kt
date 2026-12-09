package app.tether.nav

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.home.AttentionItem
import app.tether.home.DashboardViewModel
import app.tether.home.HomeHandlers
import app.tether.home.HomeScreen
import app.tether.home.HomeStartActions
import app.tether.home.NewProjectChoice
import app.tether.home.NewProjectScreen
import app.tether.home.NewProjectViewModel
import app.tether.home.ProjectHomeScreen
import app.tether.home.ProjectHomeViewModel
import app.tether.home.ProjectsScreen
import app.tether.home.ProjectsViewModel
import app.tether.home.SessionRenameHost
import app.tether.home.SessionsHandlers
import app.tether.home.SessionsScreen
import app.tether.home.SessionsViewModel
import app.tether.home.sessionRenameViewModel
import app.tether.home.sessionsNeedingYou
import app.tether.session.StartChoice

/** The start screens: Home, Projects, and Sessions. */
internal fun NavGraphBuilder.homeRoutes(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    dashboardRoute(module, nav, attentionItems)
    projectRoutes(module, nav, attentionItems)
    sessionsRoutes(module, nav, attentionItems)
}

/** Home, the start screen: the composer first. */
private fun NavGraphBuilder.dashboardRoute(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    composable(Route.Home.path) { HomeRoute(module, nav, attentionItems) }
}

@Composable
private fun HomeRoute(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    val dashboard: DashboardViewModel =
        viewModel(
            factory =
                DashboardViewModel.factory(
                    module.home,
                    module.providerGateway,
                    module.updates.state,
                    restoreStartReader(LocalContext.current),
                ),
        )
    val state by dashboard.state.collectAsStateWithLifecycle()
    var chosenId by rememberSaveable { mutableStateOf<String?>(null) }
    val choice =
        rememberSaveable(stateSaver = StartChoiceSaver) { mutableStateOf(StartChoice()) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    val project = state.projects.firstOrNull { it.id == chosenId }
    LifecycleResumeEffect(dashboard) {
        dashboard.refresh()
        onPauseOrDispose {}
    }
    LaunchedEffect(dashboard) { module.sessionChanges.changes.collect { dashboard.refresh() } }
    HomeScreen(
        state = state,
        attentionCount = sessionsNeedingYou(attentionItems.value),
        project = project,
        handlers =
            homeHandlers(nav, onDismissFailure = module::dismissFailure) { menuOpen = true },
        start = homeStartActions(module, nav, project?.id, choice) { chosenId = it },
        onDismissRestoreBanner = dashboard::dismissRestoreBanner,
    )
    if (menuOpen) {
        HomeMenuHost(
            module = module,
            nav = nav,
            projectId = project?.id,
            choice = choice.value,
            onChoice = { choice.value = it },
            onDismiss = { menuOpen = false },
        )
    }
}

/** Hides one failure from Needs you and tells the screens to read the sessions again. */
private fun AppModule.dismissFailure(failure: AttentionItem.Failure) {
    home.dismissals.dismiss(failure.sessionId, failure.updatedAt)
    sessionChanges.notifySessionsChanged()
}

private fun homeHandlers(
    nav: TetherNav,
    onDismissFailure: (AttentionItem.Failure) -> Unit,
    onOpenHomeMenu: () -> Unit,
) = HomeHandlers(
    onOpenMenu = nav::openDrawer,
    onOpenHomeMenu = onOpenHomeMenu,
    onOpenSearch = { nav.open(searchPath("")) },
    onOpenSession = { nav.open("session/${Uri.encode(it)}") },
    onOpenSessions = { nav.go(Route.Sessions) },
    onOpenAbout = { nav.go(Route.About) },
    onDismissFailure = onDismissFailure,
)

@Composable
private fun homeStartActions(
    module: AppModule,
    nav: TetherNav,
    projectId: String?,
    choice: MutableState<StartChoice>,
    onChooseProject: (String?) -> Unit,
): HomeStartActions {
    val scope = rememberCoroutineScope()
    val messages = rememberStartMessages()
    return HomeStartActions(
        onChooseProject = onChooseProject,
        onOpenExecutors = { nav.open(executorsPath(projectId)) },
        onOpenProviders = { nav.go(Route.Providers) },
        onNewProject = { choice -> nav.go(choice.route()) },
        onSend = { target, message, onNotStarted ->
            val sent = choice.value
            choice.value = StartChoice()
            val restore = {
                choice.value = sent
                onNotStarted()
            }
            if (target == null) {
                startNewChat(module, nav, scope, messages, message, restore, sent)
            } else {
                startNewSession(module, nav, target, scope, messages, message, restore, sent)
            }
        },
    )
}

/** The project list and a single project's home. */
private fun NavGraphBuilder.projectRoutes(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    composable(Route.Projects.path) {
        val projects: ProjectsViewModel =
            viewModel(factory = ProjectsViewModel.factory(module.home.projects))
        ProjectsScreen(
            viewModel = projects,
            attentionCount = sessionsNeedingYou(attentionItems.value),
            onOpenMenu = nav::openDrawer,
            onOpenProject = { nav.open(projectHomePath(it)) },
            onNewProject = { choice -> nav.go(choice.route()) },
        )
    }
    projectHomeRoute(module, nav)
    newProjectRoute(module, nav)
}

/** One project's home, with its sessions and the New session button. */
private fun NavGraphBuilder.projectHomeRoute(
    module: AppModule,
    nav: TetherNav,
) {
    composable(Routes.PROJECT_HOME) { entry ->
        val id = entry.arguments?.getString("projectId").orEmpty()
        val home: ProjectHomeViewModel =
            viewModel(
                key = id,
                factory =
                    ProjectHomeViewModel.factory(
                        id,
                        module.home.projects,
                        module.home.sessions,
                        module.sessionStarter,
                        module.providerGateway,
                        module.projectGateway,
                    ),
            )
        val state by home.state.collectAsStateWithLifecycle()
        LifecycleResumeEffect(home) {
            home.refresh()
            onPauseOrDispose {}
        }
        LaunchedEffect(home) {
            home.openedSessions.collect { nav.open("session/${Uri.encode(it)}") }
        }
        LaunchedEffect(home) { module.sessionChanges.changes.collect { home.refresh() } }
        var exporting by rememberSaveable { mutableStateOf(false) }
        val rename = sessionRenameViewModel(module.sessionGateway)
        ProjectHomeScreen(
            state = state,
            onBack = nav::back,
            onOpenSession = { nav.open("session/${Uri.encode(it)}") },
            onNewSession = home::startSession,
            onTestConnection = home::testConnection,
            onOpenProviders = { nav.go(Route.Providers) },
            onExport = { exporting = true },
            onOpenChanges = { nav.open(gitPath(id)) },
            onOpenFiles = { nav.open(filesPath(id)) },
            onRenameSession = { rename.start(it.id, it.title) },
            onTrustProjectSkills = home::setProjectSkillsTrusted,
            onDismissTrustPrompt = home::dismissTrustPrompt,
        )
        SessionRenameHost(rename = rename, onRenamed = home::refresh)
        ProjectHomeExport(module, id, state.project?.name, exporting) { exporting = false }
    }
}

@Composable
private fun ProjectHomeExport(
    module: AppModule,
    projectId: String,
    projectName: String?,
    exporting: Boolean,
    onDismiss: () -> Unit,
) {
    if (exporting && projectName != null) {
        ExportProjectHost(
            module = module,
            projectId = projectId,
            projectName = projectName,
            onDismiss = onDismiss,
        )
    }
}

/** New empty project. Create replaces this screen with the new project's home. */
private fun NavGraphBuilder.newProjectRoute(
    module: AppModule,
    nav: TetherNav,
) {
    composable(Route.NewProject.path) {
        val create: NewProjectViewModel =
            viewModel(factory = NewProjectViewModel.factory(module.projectGateway))
        val state by create.state.collectAsStateWithLifecycle()
        NewProjectScreen(
            state = state,
            onBack = nav::back,
            onNameChange = create::onNameChange,
            onCreate = create::create,
            onCreated = { id -> nav.replace(projectHomePath(id), Route.NewProject) },
        )
    }
}

/**
 * Sessions, the one list of every session. Needs attention folded into it, so the old route opens
 * the same screen and a saved link to it still works.
 */
private fun NavGraphBuilder.sessionsRoutes(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    listOf(Route.Sessions, Route.Attention).forEach { route ->
        composable(route.path) { SessionsRoute(module, nav, attentionItems) }
    }
}

@Composable
private fun SessionsRoute(
    module: AppModule,
    nav: TetherNav,
    attentionItems: State<List<AttentionItem>>,
) {
    val model: SessionsViewModel =
        viewModel(
            factory =
                SessionsViewModel.factory(
                    source = module.home.sessions,
                    actions = module.sessionGateway,
                    updates = module.updates.state,
                    onChanged = module.sessionChanges::notifySessionsChanged,
                ),
        )
    val state by model.state.collectAsStateWithLifecycle()
    val rename = sessionRenameViewModel(module.sessionGateway)
    val newSession = rememberNewSessionLauncher(module, nav)
    LifecycleResumeEffect(model) {
        model.refresh()
        onPauseOrDispose {}
    }
    LaunchedEffect(model) { module.sessionChanges.changes.collect { model.refresh() } }
    BackHandler(enabled = state.selecting || state.searching) {
        if (state.selecting) model.clearSelection() else model.setSearching(false)
    }
    SessionsScreen(
        state = state,
        attentionCount = sessionsNeedingYou(attentionItems.value),
        model = model,
        handlers =
            SessionsHandlers(
                onOpenMenu = nav::openDrawer,
                onOpenSession = { nav.open("session/${Uri.encode(it)}") },
                onOpenAbout = { nav.go(Route.About) },
                onNewSession = newSession::start,
                onRename = { rename.start(it.id, it.title) },
            ),
    )
    SessionRenameHost(rename = rename, onRenamed = model::refresh)
    NewSessionPicker(newSession)
}

/** The route for each new-project choice. */
internal fun NewProjectChoice.route(): Route =
    when (this) {
        NewProjectChoice.Clone -> Route.CloneProject
        NewProjectChoice.Empty -> Route.NewProject
        NewProjectChoice.Import -> Route.ImportProject
    }
