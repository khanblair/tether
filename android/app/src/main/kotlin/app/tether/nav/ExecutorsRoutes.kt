package app.tether.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.di.AppModule
import app.tether.settings.executors.CiRunsScreen
import app.tether.settings.executors.CiRunsViewModel
import app.tether.settings.executors.ExecutorsScreen
import app.tether.settings.executors.ExecutorsViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The CI runs list, opened from the Executors screen. */
const val SETTINGS_CI_RUNS_ROUTE = "settings/executors/runs"

private const val EXECUTORS_PROJECT_ARGUMENT = "projectId"
private const val EXECUTORS_ROUTE_PATTERN =
    "$SETTINGS_EXECUTORS_ROUTE?$EXECUTORS_PROJECT_ARGUMENT={$EXECUTORS_PROJECT_ARGUMENT}"

/** Builds the Executors route for one project, or for the most recently active one when null. */
internal fun executorsPath(projectId: String?): String =
    if (projectId == null) {
        SETTINGS_EXECUTORS_ROUTE
    } else {
        "$SETTINGS_EXECUTORS_ROUTE?$EXECUTORS_PROJECT_ARGUMENT=${encodeProjectId(projectId)}"
    }

/**
 * The Executors settings for a given project (from Agent readiness) or the most recently active
 * one, and the CI runs of the most recently active project.
 */
internal fun NavGraphBuilder.executorsRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(
        route = EXECUTORS_ROUTE_PATTERN,
        arguments =
            listOf(
                navArgument(EXECUTORS_PROJECT_ARGUMENT) {
                    type = NavType.StringType
                    nullable = true
                    defaultValue = null
                },
            ),
    ) { entry ->
        val context = LocalContext.current
        val chosenProjectId = entry.arguments?.getString(EXECUTORS_PROJECT_ARGUMENT)
        WithActiveProject(module, chosenProjectId) { projectId ->
            ExecutorsScreen(
                viewModel =
                    viewModel(
                        key = projectId.orEmpty(),
                        factory =
                            ExecutorsViewModel.factory(
                                module.executorsGateway,
                                module.linuxSetup.executorBuildConfig(context),
                                projectId,
                                linuxBackground = module.linuxBackground,
                                onLinuxReadyChanged = module.linuxActivity::reportLinuxReady,
                            ),
                    ),
                onBack = nav::back,
                onOpenCiRuns = { nav.open(SETTINGS_CI_RUNS_ROUTE) },
                onOpenLinux = { nav.open(linuxPath(projectId)) },
            )
        }
    }
    composable(SETTINGS_CI_RUNS_ROUTE) {
        val context = LocalContext.current
        WithActiveProject(module) { projectId ->
            CiRunsScreen(
                viewModel =
                    viewModel(
                        key = projectId.orEmpty(),
                        factory = CiRunsViewModel.factory(module.executorsGateway, projectId),
                    ),
                onBack = nav::back,
                onOpenUrl = { url -> openHttpsUrl(context, url) },
            )
        }
    }
}

/** The project id found on the first read. A null [id] means no project exists yet. */
private data class ActiveProject(
    val id: String?,
)

/**
 * Shows [content] with [chosenId] when a project was chosen. Otherwise it reads the most recently
 * active project off the main thread and shows [content] with its id, or with null when there is
 * no project. Nothing shows while the read runs.
 */
@Composable
internal fun WithActiveProject(
    module: AppModule,
    chosenId: String? = null,
    content: @Composable (String?) -> Unit,
) {
    val active by produceState<ActiveProject?>(null, chosenId) {
        value =
            if (chosenId != null) {
                ActiveProject(chosenId)
            } else {
                withContext(Dispatchers.IO) {
                    ActiveProject(
                        runCatching {
                            module.projectGateway
                                .list()
                                .firstOrNull()
                                ?.id
                        }.getOrNull(),
                    )
                }
            }
    }
    active?.let { content(it.id) }
}
