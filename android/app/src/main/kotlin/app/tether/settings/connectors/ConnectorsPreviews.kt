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
    ConnectorStatus(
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
    ConnectorStatus(
        configured = false,
        botName = null,
        linkedChats = emptyList(),
        pairingOpenUntilMs = null,
        lastPollMs = null,
        lastError = null,
        serviceOn = false,
    )

private val badTokenStatus = unsetStatus.copy(lastError = ConnectorFailure.BadToken)

private val discordPairedStatus =
    ConnectorStatus(
        configured = true,
        botName = "tether_discord",
        linkedChats =
            listOf(
                LinkedChat(
                    chatId = "2001",
                    label = "Blair",
                    pairedAtMs = SAMPLE_NOW_MS - 5 * MINUTE_MS,
                ),
            ),
        pairingOpenUntilMs = null,
        lastPollMs = SAMPLE_NOW_MS - MINUTE_MS,
        lastError = null,
        serviceOn = true,
    )

private fun connectorState(
    screen: ConnectorScreenState,
    pairing: PairingOffer? = null,
    tokenText: String = "",
    confirmingClear: Boolean = false,
    failure: ConnectorFailure? = null,
) = ConnectorUiState(
    screen = screen,
    tokenText = tokenText,
    pairing = pairing,
    confirmingClear = confirmingClear,
    failure = failure,
    nowMs = SAMPLE_NOW_MS,
)

private val noConnectorHandlers =
    ConnectorHandlers(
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
private fun ConnectorSample(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
) {
    Column(modifier = Modifier.padding(TetherSpace.space4)) {
        ConnectorBody(kind = kind, state = state, handlers = noConnectorHandlers)
    }
}

@Preview(name = "Telegram, paired and running, light", showBackground = true)
@Composable
internal fun TelegramPairedLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(ConnectorScreenState.Content(pairedStatus)),
        )
    }
}

@Preview(name = "Telegram, pairing code open, dark", showBackground = true)
@Composable
internal fun TelegramPairingDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(
                screen = ConnectorScreenState.Content(pairedStatus),
                pairing = PairingOffer("492817", SAMPLE_NOW_MS + SAMPLE_PAIRING_MS),
            ),
        )
    }
}

@Preview(name = "Telegram, not set up, token hidden, light", showBackground = true)
@Composable
internal fun TelegramUnsetLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(ConnectorScreenState.Content(unsetStatus)),
        )
    }
}

@Preview(name = "Telegram, token rejected, dark", showBackground = true)
@Composable
internal fun TelegramBadTokenDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(
                screen = ConnectorScreenState.Content(badTokenStatus),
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
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(ConnectorScreenState.Loading),
        )
    }
}

@Preview(name = "Telegram, could not read, dark", showBackground = true)
@Composable
internal fun TelegramFailedDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorSample(
            ChatConnectorKind.Telegram,
            connectorState(ConnectorScreenState.Failed(ConnectorFailure.Offline)),
        )
    }
}

@Preview(name = "Discord, not set up, light", showBackground = true)
@Composable
internal fun DiscordUnsetLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(ConnectorScreenState.Content(unsetStatus)),
        )
    }
}

@Preview(name = "Discord, linked and running, dark", showBackground = true)
@Composable
internal fun DiscordPairedDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(ConnectorScreenState.Content(discordPairedStatus)),
        )
    }
}

@Preview(name = "Discord, pairing code open, light", showBackground = true)
@Composable
internal fun DiscordPairingLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(
                screen = ConnectorScreenState.Content(discordPairedStatus),
                pairing = PairingOffer("217304", SAMPLE_NOW_MS + SAMPLE_PAIRING_MS),
            ),
        )
    }
}

@Preview(name = "Discord, token rejected, light", showBackground = true)
@Composable
internal fun DiscordBadTokenLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(
                screen = ConnectorScreenState.Content(badTokenStatus),
                tokenText = "sample-token",
                failure = ConnectorFailure.BadToken,
            ),
        )
    }
}

@Preview(name = "Discord, loading, dark", showBackground = true)
@Composable
internal fun DiscordLoadingDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(ConnectorScreenState.Loading),
        )
    }
}

@Preview(name = "Discord, could not read, light", showBackground = true)
@Composable
internal fun DiscordFailedLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorSample(
            ChatConnectorKind.Discord,
            connectorState(ConnectorScreenState.Failed(ConnectorFailure.Conflict)),
        )
    }
}

@Preview(name = "Connectors list, not set up, light", showBackground = true)
@Composable
internal fun ConnectorsListLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        ConnectorsScreen(
            telegram = ConnectorScreenState.Content(unsetStatus),
            discord = ConnectorScreenState.Content(unsetStatus),
            google = GoogleScreenState.SignedOut(notice = null),
            onBack = {},
            onOpenTelegram = {},
            onOpenDiscord = {},
            onOpenGoogle = {},
        )
    }
}

@Preview(name = "Connectors list, connected and token rejected, dark", showBackground = true)
@Composable
internal fun ConnectorsListDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        ConnectorsScreen(
            telegram = ConnectorScreenState.Content(pairedStatus),
            discord = ConnectorScreenState.Content(badTokenStatus),
            google = GoogleScreenState.SignedIn(account = "ada@example.com", notice = null),
            onBack = {},
            onOpenTelegram = {},
            onOpenDiscord = {},
            onOpenGoogle = {},
        )
    }
}
