package app.tether.nav

import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.settings.connectors.ConnectorsScreen
import app.tether.settings.connectors.TelegramScreen
import app.tether.settings.connectors.TelegramViewModel

/** Settings, Connectors, and the Telegram screen under it. */
internal fun NavGraphBuilder.connectorsRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_CONNECTORS_ROUTE) {
        val viewModel: TelegramViewModel =
            viewModel(factory = TelegramViewModel.factory(module.connectors.gateway))
        val state by viewModel.state.collectAsStateWithLifecycle()
        ConnectorsScreen(
            telegram = state.screen,
            onBack = nav::back,
            onOpenTelegram = { nav.open(SETTINGS_TELEGRAM_ROUTE) },
        )
    }
    composable(SETTINGS_TELEGRAM_ROUTE) {
        TelegramScreen(
            viewModel =
                viewModel(factory = TelegramViewModel.factory(module.connectors.gateway)),
            onBack = nav::back,
        )
    }
}
