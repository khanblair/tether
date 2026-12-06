package app.tether.settings.connectors

import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.settings.SettingsPage

/**
 * The Settings > Connectors list. The chat section has one row per chat connector, Telegram then
 * Discord. The files section has the Google row. Each row's subtitle is its status. The screen
 * takes the state of each connector read by the caller, so each row shows the same state as that
 * connector's screen.
 */
@Composable
fun ConnectorsScreen(
    telegram: ConnectorScreenState,
    discord: ConnectorScreenState,
    google: GoogleScreenState,
    onBack: () -> Unit,
    onOpenTelegram: () -> Unit,
    onOpenDiscord: () -> Unit,
    onOpenGoogle: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.connectors_title), onBack = onBack) {
        SectionTitle(text = stringResource(R.string.connectors_section_chat))
        ListGroup {
            ListRow(
                title = stringResource(ChatConnectorKind.Telegram.strings().title),
                subtitle = connectorRowStatus(ChatConnectorKind.Telegram, telegram),
                onClick = onOpenTelegram,
            )
            HorizontalDivider(color = TetherTheme.colors.line)
            ListRow(
                title = stringResource(ChatConnectorKind.Discord.strings().title),
                subtitle = connectorRowStatus(ChatConnectorKind.Discord, discord),
                onClick = onOpenDiscord,
            )
        }
        SectionTitle(text = stringResource(R.string.connectors_section_files))
        ListGroup {
            ListRow(
                title = stringResource(R.string.google_title),
                subtitle = googleRowStatus(google),
                onClick = onOpenGoogle,
            )
        }
    }
}

/** The Google row status: the read, a failure, the build, the sign-in, or the account. */
@Composable
internal fun googleRowStatus(state: GoogleScreenState): String =
    when (state) {
        GoogleScreenState.Loading -> stringResource(R.string.google_list_checking)
        is GoogleScreenState.Failed -> stringResource(R.string.google_list_failed)
        GoogleScreenState.NotAvailable -> stringResource(R.string.google_list_unavailable)
        is GoogleScreenState.SignedOut -> stringResource(R.string.google_list_not_signed_in)
        is GoogleScreenState.SigningIn -> stringResource(R.string.google_code_waiting)
        is GoogleScreenState.SignedIn ->
            state.account?.let { stringResource(R.string.google_signed_in_as, it) }
                ?: stringResource(R.string.google_signed_in)
    }

/** A connector's row status: the read in progress, a read failure, an error, or the setup. */
@Composable
internal fun connectorRowStatus(
    kind: ChatConnectorKind,
    state: ConnectorScreenState,
): String {
    val strings = kind.strings()
    return when (state) {
        ConnectorScreenState.Loading -> stringResource(strings.listChecking)
        is ConnectorScreenState.Failed -> stringResource(state.failure.messageRes(kind))
        is ConnectorScreenState.Content -> contentStatus(kind, state.status)
    }
}

@Composable
private fun contentStatus(
    kind: ChatConnectorKind,
    status: ConnectorStatus,
): String {
    val strings = kind.strings()
    val error = status.lastError
    val name = status.botName
    return when {
        error != null -> stringResource(error.messageRes(kind))
        !status.configured -> stringResource(strings.listNotSetUp)
        name != null -> stringResource(R.string.connectors_connected_as, name)
        else -> stringResource(strings.listConnected)
    }
}
