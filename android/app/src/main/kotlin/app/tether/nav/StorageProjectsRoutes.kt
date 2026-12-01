package app.tether.nav

import android.text.format.Formatter
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.R
import app.tether.di.AppModule
import app.tether.projectarchive.ContentResolverArchiveFiles
import app.tether.storage.archive.ArchiveSheetDeps
import app.tether.storage.projects.ProjectsStorageScreen
import app.tether.storage.projects.ProjectsStorageViewModel

/** The projects storage screen, opened from Settings > Storage. */
const val SETTINGS_STORAGE_PROJECTS_ROUTE = "settings/data/projects"

/**
 * Registers the projects storage screen. A successful delete reports through the snackbar with
 * the freed size.
 */
internal fun NavGraphBuilder.storageProjectsRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_STORAGE_PROJECTS_ROUTE) {
        ProjectsStorageRoute(module = module, onBack = nav::back)
    }
}

@Composable
private fun ProjectsStorageRoute(
    module: AppModule,
    onBack: () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val viewModel: ProjectsStorageViewModel =
        viewModel(
            factory =
                ProjectsStorageViewModel.factory(module.storageGateway) { name, freedBytes ->
                    module.messages.show(
                        context.getString(
                            R.string.storage_projects_deleted,
                            name,
                            Formatter.formatShortFileSize(context, freedBytes),
                        ),
                    )
                },
        )
    val archive =
        remember(module, context) {
            ArchiveSheetDeps(
                storage = module.storageGateway,
                projectArchive = module.projectArchiveGateway,
                files = ContentResolverArchiveFiles(context),
                showMessage = { text -> module.messages.show(text) },
            )
        }
    ProjectsStorageScreen(viewModel = viewModel, archive = archive, onBack = onBack)
}
