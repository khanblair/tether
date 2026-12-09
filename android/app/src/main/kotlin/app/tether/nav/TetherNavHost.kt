package app.tether.nav

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import app.tether.artifacts.LocalArtifactOpener
import app.tether.design.components.TetherSnackbarHost
import app.tether.design.components.TetherToastHost
import app.tether.design.tokens.TetherSpace
import app.tether.di.AppModule
import app.tether.home.AttentionViewModel
import app.tether.home.DrawerLinks
import app.tether.home.DrawerSessionActions
import app.tether.home.HomeDrawer
import app.tether.home.SessionRenameHost
import app.tether.home.SessionSummary
import app.tether.home.sessionRenameViewModel
import app.tether.home.sessionsNeedingYou
import app.tether.updates.UpdatePromptHost
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The app's navigation graph and its chrome: the drawer that opens from the top bars, and the
 * snackbar host that shows messages from [AppModule.messages], and the update prompt, which is
 * held back while [updatePromptAllowed] is false (the app is locked). Screens live in the route
 * files.
 */
@Composable
fun TetherNavHost(
    module: AppModule,
    updatePromptAllowed: Boolean = true,
) {
    val navController = rememberNavController()
    val context = LocalContext.current
    val start = remember { startRoute(settingsDepsOf(context).store) }
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val nav =
        remember(navController, drawerState, scope) {
            TetherNav(navController, drawerState, scope)
        }
    val attentionModel: AttentionViewModel =
        viewModel(factory = AttentionViewModel.factory(module.home.sessions, module.updates.state))
    val attention by attentionModel.items.collectAsStateWithLifecycle()
    // The routes read this state, so a screen sees the list change. A plain list would be frozen
    // in the navigation graph when it was built.
    val attentionState = rememberUpdatedState(attention)
    val currentRoute =
        navController
            .currentBackStackEntryAsState()
            .value
            ?.destination
            ?.route
    LaunchedEffect(currentRoute) { attentionModel.refresh() }
    LaunchedEffect(attentionModel) {
        module.sessionChanges.changes.collect { attentionModel.refresh() }
    }
    val snackbars = remember { SnackbarHostState() }
    val toasts = remember { SnackbarHostState() }
    val shared by module.shareInbox.pending.collectAsStateWithLifecycle()
    val pendingRoute by module.pendingRoute.collectAsStateWithLifecycle()
    LaunchedEffect(pendingRoute) {
        pendingRoute?.let { path ->
            nav.open(path)
            module.consumePendingRoute()
        }
    }
    LaunchedEffect(shared?.value) {
        if (shared != null && currentRoute != "share-project") nav.open("share-project")
    }
    BackHandler(enabled = drawerState.isOpen) { scope.launch { drawerState.close() } }
    SnackbarMessages(module = module, snackbars = snackbars, toasts = toasts)
    UpdatePromptHost(
        controller = module.updates,
        allowed = updatePromptAllowed && currentRoute != Route.Onboarding.path,
    )
    ModalNavigationDrawer(
        drawerState = drawerState,
        // Swipe to open only on Home and Projects. Gestures also cover tapping the dimmed area and
        // swiping the open drawer away, so they stay on while it is open, on every screen.
        gesturesEnabled =
            drawerState.isOpen ||
                currentRoute == Route.Home.path ||
                currentRoute == Route.Projects.path ||
                currentRoute == Route.Sessions.path,
        drawerContent = {
            DrawerHost(
                module = module,
                nav = nav,
                drawerState = drawerState,
                currentRoute = currentRoute,
                attentionCount = sessionsNeedingYou(attention),
            )
        },
    ) {
        // The whole keyboard height, so the screen ends at the top of the keyboard. The keyboard
        // covers the navigation bar, and this padding counts that space as used, so the screens'
        // Scaffolds add no bar padding of their own while the keyboard is up.
        Box(modifier = Modifier.fillMaxSize().imePadding()) {
            CompositionLocalProvider(
                LocalArtifactOpener provides { id -> nav.open(artifactViewPath(id)) },
            ) {
                NavHost(navController = navController, startDestination = start) {
                    tetherNavRoutes(module, nav, attentionState, shared)
                }
            }
            TetherSnackbarHost(
                hostState = snackbars,
                modifier =
                    Modifier
                        .align(Alignment.BottomCenter)
                        .windowInsetsPadding(WindowInsets.navigationBars),
            )
            TetherToastHost(
                hostState = toasts,
                modifier =
                    Modifier
                        .align(Alignment.TopCenter)
                        .windowInsetsPadding(WindowInsets.statusBars)
                        .padding(top = TetherSpace.space2),
            )
        }
    }
}

/**
 * Shows each message from [AppModule.messages]. A message with an action is a snackbar at the
 * bottom and runs its action; one without is a toast at the top.
 */
@Composable
private fun SnackbarMessages(
    module: AppModule,
    snackbars: SnackbarHostState,
    toasts: SnackbarHostState,
) {
    LaunchedEffect(module) {
        module.messages.flow.collect { message ->
            if (message.actionLabel == null) {
                toasts.showSnackbar(message = message.text, duration = SnackbarDuration.Short)
            } else {
                val result =
                    snackbars.showSnackbar(
                        message = message.text,
                        actionLabel = message.actionLabel,
                        duration = SnackbarDuration.Long,
                    )
                if (result == SnackbarResult.ActionPerformed) message.onAction?.invoke()
            }
        }
    }
}

/** The drawer's content. Its session list lives here, and every item closes the drawer. */
@Composable
private fun DrawerHost(
    module: AppModule,
    nav: TetherNav,
    drawerState: DrawerState,
    currentRoute: String?,
    attentionCount: Int,
) {
    val reloads = remember { mutableIntStateOf(0) }
    val sessions by produceState(
        emptyList<SessionSummary>(),
        drawerState.currentValue,
        reloads.intValue,
    ) {
        value = withContext(Dispatchers.IO) { module.home.sessions.sessions() }
    }
    LaunchedEffect(module) {
        module.sessionChanges.changes.collect { reloads.intValue++ }
    }
    val drawerVisibility by module.drawerPreferences.visibility.collectAsStateWithLifecycle()
    val now = remember(drawerState.currentValue) { System.currentTimeMillis() }
    val rename = sessionRenameViewModel(module.sessionGateway)
    HomeDrawer(
        sessions = sessions,
        currentRoute = currentRoute,
        attentionCount = attentionCount,
        visibility = drawerVisibility,
        now = now,
        links =
            DrawerLinks(
                onOpenHome = { nav.closeThen { nav.goTopLevel(Route.Home) } },
                onDestination = { route -> nav.closeThen { nav.goTopLevel(route) } },
                onOpenSettings = { nav.closeThen { nav.go(Route.Settings) } },
                onOpenSkills = { nav.closeThen { nav.open(SKILLS_MEMORY_ROUTE) } },
                onOpenSearch = { nav.closeThen { nav.open(searchPath("")) } },
            ),
        actions =
            DrawerSessionActions(
                onOpenSession = { nav.closeThen { nav.open("session/${Uri.encode(it)}") } },
                onRenameSession = { rename.start(it.id, it.title) },
                onNewSession = { nav.closeThen { nav.newChat() } },
            ),
        preferences = module.drawerPreferences,
    )
    SessionRenameHost(rename = rename, onRenamed = { reloads.intValue++ })
}
