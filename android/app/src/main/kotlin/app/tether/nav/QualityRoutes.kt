package app.tether.nav

import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.settings.quality.QualitySettingsScreen
import app.tether.settings.quality.QualityViewModel

/** The quality gate limits of the most recently active project. */
internal fun NavGraphBuilder.qualityRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_QUALITY_ROUTE) {
        WithActiveProject(module) { projectId ->
            QualitySettingsScreen(
                viewModel =
                    viewModel(
                        key = projectId.orEmpty(),
                        factory = QualityViewModel.factory(module.qualityGateway, projectId),
                    ),
                onBack = nav::back,
                onNewProject = { nav.open(Route.NewProject.path) },
            )
        }
    }
}
