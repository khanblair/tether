package app.tether.nav

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.di.AppModule
import app.tether.search.FileRecentSearches
import app.tether.search.GlobalSearchScreen
import app.tether.search.GlobalSearchViewModel
import app.tether.search.RECENT_SEARCHES_FILE
import app.tether.search.buildSearchSources
import java.io.File

/** The search route. Both arguments are optional; an empty project means no project is in view. */
const val SEARCH_ROUTE = "search?query={query}&project={project}"

/** The search path for [query], with [projectId] when a project is in view. */
fun searchPath(
    query: String,
    projectId: String? = null,
): String = "search?query=${Uri.encode(query)}&project=${Uri.encode(projectId.orEmpty())}"

/** The search screen. It finds anything in the app and opens it from a tap on a result. */
internal fun NavGraphBuilder.searchRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(
        route = SEARCH_ROUTE,
        arguments =
            listOf(
                navArgument(QUERY_ARG) {
                    type = NavType.StringType
                    defaultValue = ""
                },
                navArgument(PROJECT_ARG) {
                    type = NavType.StringType
                    defaultValue = ""
                },
            ),
    ) { entry ->
        SearchRoute(
            module = module,
            nav = nav,
            query = entry.arguments?.getString(QUERY_ARG).orEmpty(),
            projectId = entry.arguments?.getString(PROJECT_ARG).orEmpty(),
        )
    }
}

@Composable
private fun SearchRoute(
    module: AppModule,
    nav: TetherNav,
    query: String,
    projectId: String,
) {
    val context = LocalContext.current
    val project = projectId.ifBlank { null }
    val viewModel: GlobalSearchViewModel =
        viewModel(
            factory =
                remember(context, module, project, query) {
                    GlobalSearchViewModel.factory(
                        sources =
                            buildSearchSources(module, context, settingsDepsOf(context).models),
                        recents = FileRecentSearches(File(context.filesDir, RECENT_SEARCHES_FILE)),
                        projectId = project,
                        initialQuery = query,
                    )
                },
        )
    GlobalSearchScreen(
        viewModel = viewModel,
        hasProject = project != null,
        onBack = nav::back,
        onOpen = { target -> nav.open(target.routePath()) },
    )
}

private const val QUERY_ARG = "query"
private const val PROJECT_ARG = "project"
