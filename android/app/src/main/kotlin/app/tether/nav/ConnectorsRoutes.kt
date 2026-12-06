package app.tether.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.settings.connectors.ChatConnectorKind
import app.tether.settings.connectors.ConnectorScreen
import app.tether.settings.connectors.ConnectorViewModel
import app.tether.settings.connectors.ConnectorsGateway
import app.tether.settings.connectors.ConnectorsScreen
import app.tether.settings.connectors.GoogleScreen
import app.tether.settings.connectors.GoogleViewModel

/** Settings, Connectors, and the chat connector and Google screens under it. */
internal fun NavGraphBuilder.connectorsRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    connectorsListRoute(module, nav)
    chatConnectorRoute(
        SETTINGS_TELEGRAM_ROUTE,
        ChatConnectorKind.Telegram,
        module.connectors.telegram.gateway,
        nav,
    )
    chatConnectorRoute(
        SETTINGS_DISCORD_ROUTE,
        ChatConnectorKind.Discord,
        module.connectors.discord.gateway,
        nav,
    )
    composable(SETTINGS_GOOGLE_ROUTE) {
        GoogleScreen(
            viewModel = viewModel(key = GOOGLE_KEY, factory = googleFactory(module)),
            onBack = nav::back,
        )
    }
}

/**
 * The list. It reads each connector again on resume, so a row shows the change made on the screen
 * the person just left.
 */
private fun NavGraphBuilder.connectorsListRoute(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_CONNECTORS_ROUTE) {
        val telegram: ConnectorViewModel = chatViewModel(ChatConnectorKind.Telegram, module)
        val discord: ConnectorViewModel = chatViewModel(ChatConnectorKind.Discord, module)
        val google: GoogleViewModel =
            viewModel(key = GOOGLE_KEY, factory = googleFactory(module))
        val telegramState by telegram.state.collectAsStateWithLifecycle()
        val discordState by discord.state.collectAsStateWithLifecycle()
        val googleState by google.state.collectAsStateWithLifecycle()
        LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
            telegram.refresh()
            discord.refresh()
            google.refresh()
        }
        ConnectorsScreen(
            telegram = telegramState.screen,
            discord = discordState.screen,
            google = googleState.screen,
            onBack = nav::back,
            onOpenTelegram = { nav.open(SETTINGS_TELEGRAM_ROUTE) },
            onOpenDiscord = { nav.open(SETTINGS_DISCORD_ROUTE) },
            onOpenGoogle = { nav.open(SETTINGS_GOOGLE_ROUTE) },
        )
    }
}

private fun NavGraphBuilder.chatConnectorRoute(
    route: String,
    kind: ChatConnectorKind,
    gateway: ConnectorsGateway,
    nav: TetherNav,
) {
    composable(route) {
        ConnectorScreen(
            kind = kind,
            viewModel =
                viewModel(
                    key = kind.name.lowercase(),
                    factory = ConnectorViewModel.factory(gateway),
                ),
            onBack = nav::back,
        )
    }
}

@Composable
private fun chatViewModel(
    kind: ChatConnectorKind,
    module: AppModule,
): ConnectorViewModel =
    viewModel(
        key = kind.name.lowercase(),
        factory =
            ConnectorViewModel.factory(
                when (kind) {
                    ChatConnectorKind.Telegram -> module.connectors.telegram.gateway
                    ChatConnectorKind.Discord -> module.connectors.discord.gateway
                },
            ),
    )

private fun googleFactory(module: AppModule) =
    GoogleViewModel.factory(module.connectors.google.gateway)

private const val GOOGLE_KEY = "google"
