package app.tether.settings.connectors

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.settings.SettingsPage

/**
 * The Settings > Connectors list. It has one row for now, Telegram, whose subtitle is its status.
 * The screen takes the Telegram state read by the caller, so the row shows the same state as the
 * Telegram screen.
 */
@Composable
fun ConnectorsScreen(
    telegram: TelegramScreenState,
    onBack: () -> Unit,
    onOpenTelegram: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.connectors_title), onBack = onBack) {
        SectionTitle(text = stringResource(R.string.connectors_section_chat))
        ListGroup {
            ListRow(
                title = stringResource(R.string.connectors_telegram_title),
                subtitle = telegramRowStatus(telegram),
                onClick = onOpenTelegram,
            )
        }
    }
}

/** The Telegram row's status: the read in progress, a read failure, an error, or the setup. */
@Composable
internal fun telegramRowStatus(telegram: TelegramScreenState): String =
    when (telegram) {
        TelegramScreenState.Loading -> stringResource(R.string.connectors_telegram_checking)
        is TelegramScreenState.Failed -> stringResource(telegram.failure.messageRes())
        is TelegramScreenState.Content -> contentStatus(telegram.status)
    }

@Composable
private fun contentStatus(status: TelegramStatus): String {
    val error = status.lastError
    val name = status.botName
    return when {
        error != null -> stringResource(error.messageRes())
        !status.configured -> stringResource(R.string.connectors_telegram_not_set_up)
        name != null -> stringResource(R.string.connectors_connected_as, name)
        else -> stringResource(R.string.connectors_telegram_connected)
    }
}
