package app.tether.nav

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.R
import app.tether.di.AppModule
import app.tether.home.AttentionItem
import app.tether.home.ProjectSummary
import app.tether.share.ShareIntakeResult
import app.tether.share.ShareProjectScreen
import app.tether.share.SharedText
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Registers the app routes that share the main navigation host. */
internal fun NavGraphBuilder.tetherNavRoutes(
    module: AppModule,
    nav: TetherNav,
    attention: State<List<AttentionItem>>,
    shared: SharedText?,
) {
    registerPrimaryRoutes(module, nav, attention)
    shareProjectRoute(module, nav, shared)
    sessionRoute(module, nav)
}

private fun NavGraphBuilder.registerPrimaryRoutes(
    module: AppModule,
    nav: TetherNav,
    attention: State<List<AttentionItem>>,
) {
    onboardingRoutes(module = module, nav = nav)
    homeRoutes(module = module, nav = nav, attentionItems = attention)
    settingsRoutes(module = module, nav = nav)
    projectArchiveRoutes(module = module, nav = nav)
    gitRoutes(module = module, nav = nav)
    sessionSheetRoutes(
        settings = module.sessionSettings,
        onBack = nav::back,
        onOpenSession = { nav.open("session/${Uri.encode(it)}") },
    )
    placeholderRoutes(nav = nav)
    memoryRoutes(gateways = module.memoryArea, nav = nav)
    filesRoutes(gateway = module.filesGateway, messages = module.messages, nav = nav)
    previewRoutes(module = module, nav = nav)
    linuxRoutes(module = module, nav = nav)
    runsRoutes(module = module, nav = nav)
    artifactRoutes(module = module, nav = nav)
    scheduleRoutes(module = module, nav = nav)
    readinessRoutes(module = module, nav = nav)
    commandInfoRoutes(module = module, nav = nav)
}

private fun NavGraphBuilder.shareProjectRoute(
    module: AppModule,
    nav: TetherNav,
    shared: SharedText?,
) {
    composable("share-project") {
        val context = LocalContext.current
        val scope = rememberCoroutineScope()
        val projects by produceState(emptyList<ProjectSummary>()) {
            value = withContext(Dispatchers.IO) { module.home.projects.projects() }
        }
        ShareProjectScreen(
            shared = shared,
            projects = projects,
            onChoose = { projectId ->
                module.shareInbox.chooseProject(projectId)
                launchShareIntake(module, projectId, context, scope, nav)
            },
            onBack = {
                module.shareInbox.clear()
                nav.back()
            },
        )
    }
}

private fun launchShareIntake(
    module: AppModule,
    projectId: String,
    context: Context,
    scope: CoroutineScope,
    nav: TetherNav,
) {
    scope.launch {
        val share = module.shareInbox.pending.value ?: return@launch
        val result =
            withContext(Dispatchers.IO) {
                module.shareIntake.start(
                    share,
                    projectId,
                    context.getString(R.string.share_attached_files),
                )
            }
        showShareIntakeResult(result, module, context, nav)
    }
}

private fun showShareIntakeResult(
    result: ShareIntakeResult,
    module: AppModule,
    context: Context,
    nav: TetherNav,
) {
    when (result) {
        is ShareIntakeResult.Started -> {
            module.shareInbox.clear()
            val draft = Uri.encode(result.draft)
            val image = result.imagePath?.let(Uri::encode)
            val suffix =
                buildString {
                    append("?draft=")
                    append(draft)
                    if (image != null) {
                        append("&image=")
                        append(image)
                    }
                }
            nav.open("session/${Uri.encode(result.sessionId)}$suffix")
        }
        is ShareIntakeResult.TooLarge ->
            module.messages.show(
                context.getString(
                    R.string.share_file_too_large,
                    result.name,
                ),
            )
        ShareIntakeResult.Failed ->
            module.messages.show(
                context.getString(R.string.share_start_failed),
            )
    }
}

private fun NavGraphBuilder.sessionRoute(
    module: AppModule,
    nav: TetherNav,
) {
    composable(
        route = "session/{sessionId}?draft={draft}&image={image}",
        arguments =
            listOf(
                navArgument("draft") {
                    type = NavType.StringType
                    nullable = true
                    defaultValue = null
                },
                navArgument("image") {
                    type = NavType.StringType
                    nullable = true
                    defaultValue = null
                },
            ),
    ) { entry ->
        SessionRoute(
            module = module,
            nav = nav,
            sessionId = entry.arguments?.getString("sessionId"),
            draft = entry.arguments?.getString("draft"),
            image = entry.arguments?.getString("image"),
        )
    }
}
