package app.tether.nav

import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.storage.retention.HistoryStorageScreen
import app.tether.storage.retention.HistoryStorageViewModel
import app.tether.storage.retention.RewindStorageScreen
import app.tether.storage.retention.RewindStorageViewModel

/** The Rewind data screen, under Settings > Storage. */
const val SETTINGS_STORAGE_REWIND_ROUTE = "settings/data/rewind"

/** The Sessions and history screen, under Settings > Storage. */
const val SETTINGS_STORAGE_HISTORY_ROUTE = "settings/data/history"

/** Registers the Rewind data and Sessions and history routes. The main session calls it. */
internal fun NavGraphBuilder.storageRetentionRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_STORAGE_REWIND_ROUTE) {
        val appContext = LocalContext.current.applicationContext
        val deps = settingsDepsOf(appContext)
        val viewModel: RewindStorageViewModel =
            viewModel(
                factory =
                    viewModelFactory {
                        initializer {
                            RewindStorageViewModel(
                                gateway = module.storageGateway,
                                usageBytes = { deps.storage.usage().checkpointBlobs },
                            )
                        }
                    },
            )
        RewindStorageScreen(viewModel = viewModel, onBack = nav::back)
    }
    composable(SETTINGS_STORAGE_HISTORY_ROUTE) {
        val viewModel: HistoryStorageViewModel =
            viewModel(
                factory =
                    viewModelFactory {
                        initializer { HistoryStorageViewModel(module.storageGateway) }
                    },
            )
        HistoryStorageScreen(viewModel = viewModel, onBack = nav::back)
    }
}
