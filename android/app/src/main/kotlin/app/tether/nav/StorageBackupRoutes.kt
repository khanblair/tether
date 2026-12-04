package app.tether.nav

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.di.createBackupGateway
import app.tether.projectarchive.ContentResolverArchiveFiles
import app.tether.storage.backup.BackupCreateViewModel
import app.tether.storage.backup.BackupRestoreScreen
import app.tether.storage.backup.BackupRestoreViewModel
import app.tether.storage.resources.CoreResourceGateway
import app.tether.storage.resources.ResourceUsageViewModel
import java.time.ZoneId

/** The "Backup and restore" screen, opened from Settings > Storage. */
const val SETTINGS_BACKUP_ROUTE = "settings/data/backup"

/** Registers the backup and restore screen. */
internal fun NavGraphBuilder.storageBackupRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_BACKUP_ROUTE) {
        BackupRoute(module = module, onBack = nav::back)
    }
}

/** The factory for the Storage screen's resource readout, over the app's folders. */
internal fun resourceUsageFactory(context: Context) =
    viewModelFactory {
        initializer {
            ResourceUsageViewModel(
                CoreResourceGateway(
                    dataRoot = context.filesDir.absolutePath,
                    cacheRoot = context.cacheDir.absolutePath,
                ),
            )
        }
    }

@Composable
private fun BackupRoute(
    module: AppModule,
    onBack: () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val files = remember(context) { ContentResolverArchiveFiles(context) }
    val backup = remember(context) { createBackupGateway(context) }
    val createModel: BackupCreateViewModel =
        viewModel(
            factory =
                viewModelFactory {
                    initializer {
                        BackupCreateViewModel(
                            storage = module.storageGateway,
                            backup = backup,
                            files = files,
                            nowMs = { System.currentTimeMillis() },
                            zone = ZoneId.systemDefault(),
                        )
                    }
                },
        )
    val restoreModel: BackupRestoreViewModel =
        viewModel(
            factory =
                viewModelFactory {
                    initializer { BackupRestoreViewModel(backup = backup, files = files) }
                },
        )
    BackupRestoreScreen(create = createModel, restore = restoreModel, onBack = onBack)
}
