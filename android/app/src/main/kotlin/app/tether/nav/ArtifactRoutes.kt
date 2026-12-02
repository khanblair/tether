package app.tether.nav

import android.net.Uri
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.artifacts.ArtifactEditorScreen
import app.tether.artifacts.ArtifactLibraryScreen
import app.tether.di.AppModule

/** Artifact library and editor routes. Drawer visibility does not remove these direct links. */
internal fun NavGraphBuilder.artifactRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(Route.Artifacts.path) {
        ArtifactLibraryScreen(
            gateway = module.artifactGateway,
            onBack = nav::back,
            onOpenArtifact = { id -> nav.open("artifacts/${Uri.encode(id)}") },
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
