package app.tether.nav

import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.settings.connectors.ChatConnectorKind
import app.tether.settings.connectors.ConnectorScreen
import app.tether.settings.connectors.ConnectorViewModel
import app.tether.settings.connectors.ConnectorsScreen

/** Settings, Connectors, and the chat connector screens under it. */
internal fun NavGraphBuilder.connectorsRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_CONNECTORS_ROUTE) {
        val telegram: ConnectorViewModel =
            viewModel(
                key = "telegram",
                factory = ConnectorViewModel.factory(module.connectors.gateway),
            )
        val discord: ConnectorViewModel =
            viewModel(
                key = "discord",
                factory = ConnectorViewModel.factory(module.discordConnectors.gateway),
            )
        val telegramState by telegram.state.collectAsStateWithLifecycle()
        val discordState by discord.state.collectAsStateWithLifecycle()
        ConnectorsScreen(
            telegram = telegramState.screen,
            discord = discordState.screen,
            onBack = nav::back,
            onOpenTelegram = { nav.open(SETTINGS_TELEGRAM_ROUTE) },
            onOpenDiscord = { nav.open(SETTINGS_DISCORD_ROUTE) },
        )
    }
    composable(SETTINGS_TELEGRAM_ROUTE) {
        ConnectorScreen(
            kind = ChatConnectorKind.Telegram,
            viewModel =
                viewModel(
                    key = "telegram",
                    factory = ConnectorViewModel.factory(module.connectors.gateway),
                ),
            onBack = nav::back,
        )
    }
    composable(SETTINGS_DISCORD_ROUTE) {
        ConnectorScreen(
            kind = ChatConnectorKind.Discord,
            viewModel =
                viewModel(
                    key = "discord",
                    factory = ConnectorViewModel.factory(module.discordConnectors.gateway),
                ),
            onBack = nav::back,
        )
    }
}
