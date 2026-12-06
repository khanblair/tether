package app.tether.settings.connectors

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.tokens.TetherSpace

private const val SAMPLE_NOW_MS = 1_800_000_000_000L
private const val SAMPLE_PAIRING_MS = 581_000L
private const val MINUTE_MS = 60_000L

private val pairedStatus =
    TelegramStatus(
        configured = true,
        botName = "tether_bot",
        linkedChats =
            listOf(
                LinkedChat(
                    chatId = "1001",
                    label = "Blair",
                    pairedAtMs = SAMPLE_NOW_MS - 3 * MINUTE_MS,
                ),
            ),
        pairingOpenUntilMs = null,
        lastPollMs = SAMPLE_NOW_MS - 2 * MINUTE_MS,
        lastError = null,
        serviceOn = true,
    )

private val unsetStatus =
    TelegramStatus(
        configured = false,
        botName = null,
        linkedChats = emptyList(),
        pairingOpenUntilMs = null,
        lastPollMs = null,
        lastError = null,
        serviceOn = false,
    )

private val badTokenStatus = unsetStatus.copy(lastError = ConnectorFailure.BadToken)

private fun telegramState(
    screen: TelegramScreenState,
    pairing: PairingOffer? = null,
    tokenText: String = "",
    confirmingClear: Boolean = false,
    failure: ConnectorFailure? = null,
) = TelegramUiState(
    screen = screen,
    tokenText = tokenText,
    pairing = pairing,
    confirmingClear = confirmingClear,
    failure = failure,
    nowMs = SAMPLE_NOW_MS,
)

private val noTelegramHandlers =
    TelegramHandlers(
        onTokenChange = {},
        onPaste = {},
        onSave = {},
        onPair = {},
        onUnpair = {},
        onToggleService = {},
        onRemove = {},
        onConfirmRemove = {},
        onDismissRemove = {},
        onRetry = {},
    )

@Composable
private fun TelegramSample(state: TelegramUiState) {
    Column(modifier = Modifier.padding(TetherSpace.space4)) {
        TelegramBody(state = state, handlers = noTelegramHandlers)
    }
}

@Preview(name = "Telegram, paired and running, light", showBackground = true)
@Composable
internal fun TelegramPairedLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        TelegramSample(telegramState(TelegramScreenState.Content(pairedStatus)))
    }
}

@Preview(name = "Telegram, pairing code open, dark", showBackground = true)
@Composable
internal fun TelegramPairingDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        TelegramSample(
            telegramState(
                screen = TelegramScreenState.Content(pairedStatus),
                pairing = PairingOffer("492817", SAMPLE_NOW_MS + SAMPLE_PAIRING_MS),
            ),
        )
    }
}

@Preview(name = "Telegram, not set up, token hidden, light", showBackground = true)
@Composable
internal fun TelegramUnsetLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        TelegramSample(telegramState(TelegramScreenState.Content(unsetStatus)))
    }
}

@Preview(name = "Telegram, token rejected, dark", showBackground = true)
@Composable
internal fun TelegramBadTokenDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        TelegramSample(
            telegramState(
                screen = TelegramScreenState.Content(badTokenStatus),
                tokenText = "123456789:sample",
                failure = ConnectorFailure.BadToken,
            ),
        )
    }
}

@Preview(name = "Telegram, loading, light", showBackground = true)
@Composable
internal fun TelegramLoadingLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        TelegramSample(telegramState(TelegramScreenState.Loading))
    }
}

@Preview(name = "Telegram, could not read, dark", showBackground = true)
@Composable
internal fun TelegramFailedDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        TelegramSample(telegramState(TelegramScreenState.Failed(ConnectorFailure.Offline)))
    }
}

@Preview(name = "Connectors list, not set up, light", showBackground = true)
@Composable
internal fun ConnectorsListLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorsScreen(
            telegram = TelegramScreenState.Content(unsetStatus),
            onBack = {},
            onOpenTelegram = {},
        )
    }
}

@Preview(name = "Connectors list, connected, dark", showBackground = true)
@Composable
internal fun ConnectorsListDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorsScreen(
            telegram = TelegramScreenState.Content(pairedStatus),
            onBack = {},
            onOpenTelegram = {},
        )
    }
}
