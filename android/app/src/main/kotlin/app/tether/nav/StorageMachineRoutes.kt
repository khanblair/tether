package app.tether.nav

import androidx.compose.runtime.Composable
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.storage.machine.LinuxStorageScreen
import app.tether.storage.machine.LinuxStorageViewModel
import app.tether.storage.machine.PacksStorageScreen
import app.tether.storage.machine.PacksStorageViewModel
import app.tether.storage.machine.isLinuxRunning

/** The Linux mode storage screen, opened from Settings > Storage. */
const val SETTINGS_STORAGE_LINUX_ROUTE = "settings/data/linux"

/** The sandbox packs storage screen, opened from Settings > Storage. */
const val SETTINGS_STORAGE_PACKS_ROUTE = "settings/data/packs"

/** Registers the Linux mode and sandbox packs storage screens. */
internal fun NavGraphBuilder.storageMachineRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_STORAGE_LINUX_ROUTE) {
        LinuxStorageRoute(module = module, onBack = nav::back)
    }
    composable(SETTINGS_STORAGE_PACKS_ROUTE) {
        PacksStorageRoute(module = module, onBack = nav::back)
    }
}

@Composable
private fun LinuxStorageRoute(
    module: AppModule,
    onBack: () -> Unit,
) {
    val viewModel: LinuxStorageViewModel =
        viewModel(
            factory =
                LinuxStorageViewModel.factory(
                    gateway = module.storageGateway,
                    linuxInUse = { isLinuxRunning(module.linuxActivity.currentState()) },
                    onLinuxRemoved = { module.linuxActivity.reportLinuxReady(false) },
                ),
        )
    LinuxStorageScreen(viewModel = viewModel, onBack = onBack)
}

@Composable
private fun PacksStorageRoute(
    module: AppModule,
    onBack: () -> Unit,
) {
    val viewModel: PacksStorageViewModel =
        viewModel(factory = PacksStorageViewModel.factory(module.storageGateway))
    PacksStorageScreen(viewModel = viewModel, onBack = onBack)
}
