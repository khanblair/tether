package app.tether.nav

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.artifacts.ArtifactEditorScreen
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactLibraryScreen
import app.tether.artifacts.intentRes
import app.tether.di.AppModule

/** Artifact library and editor routes. Drawer visibility does not remove these direct links. */
internal fun NavGraphBuilder.artifactRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(Route.Artifacts.path) {
        val scope = rememberCoroutineScope()
        val messages = rememberStartMessages()
        val intents = rememberArtifactIntents()
        ArtifactLibraryScreen(
            gateway = module.artifactGateway,
            onBack = nav::back,
            onOpenArtifact = { id -> nav.open("artifacts/${Uri.encode(id)}") },
            onOpenText = { id -> nav.open(artifactViewPath(id)) },
            onStartArtifact = { format, message, onNotStarted ->
                val draft = message.copy(text = intents.getValue(format) + message.text)
                startNewChat(module, nav, scope, messages, draft, onNotStarted)
            },
        )
    }
    composable(
        route = ARTIFACT_VIEW_ROUTE,
        arguments = listOf(navArgument("artifactId") { type = NavType.StringType }),
    ) { entry ->
        ArtifactViewerRoute(
            module = module,
            nav = nav,
            id = requireNotNull(entry.arguments?.getString("artifactId")),
        )
    }
    composable(
        route = "artifacts/{artifactId}",
        arguments = listOf(navArgument("artifactId") { type = NavType.StringType }),
    ) { entry ->
        ArtifactEditorScreen(
            gateway = module.artifactGateway,
            artifactId = requireNotNull(entry.arguments?.getString("artifactId")),
            onBack = nav::back,
            onOpenProject = { id -> nav.open(projectHomePath(id)) },
            onOpenSession = { id -> nav.open("session/${Uri.encode(id)}") },
        )
    }
}

/** The words that start the first message for each format, such as "Make a document: ". */
@Composable
private fun rememberArtifactIntents(): Map<ArtifactFormat, String> =
    ArtifactFormat.entries.associateWith { stringResource(it.intentRes()) }
