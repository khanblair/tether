package app.tether.settings.connectors

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.DangerButton
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SecretField
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace
import app.tether.storage.ConfirmDestructiveSheet

/** The setup steps of [kind], as plain text, with the note under them when the kind has one. */
@Composable
internal fun SetupSteps(kind: ChatConnectorKind) {
    val strings = kind.strings()
    SectionTitle(text = stringResource(R.string.connectors_setup_title))
    val style = MaterialTheme.typography.bodyMedium
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        strings.setupSteps.forEach { step ->
            Text(text = stringResource(step), style = style)
        }
        strings.setupNote?.let { note ->
            Text(
                text = stringResource(note),
                style = style,
                color = TetherTheme.colors.text2,
            )
        }
    }
}

/**
 * The bot token. The field is masked until the person shows it. Test and save checks the token
 * with the connector, and the field clears after a good save.
 */
@Composable
internal fun TokenSection(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    status: ConnectorStatus,
    handlers: ConnectorHandlers,
) {
    var revealed by rememberSaveable { mutableStateOf(false) }
    SectionTitle(text = stringResource(R.string.connectors_token_section))
    SecretField(
        value = state.tokenText,
        onValueChange = handlers.onTokenChange,
        label = stringResource(R.string.connectors_token_label),
        revealed = revealed,
        onToggleReveal = { revealed = !revealed },
        revealLabel = stringResource(R.string.connectors_token_reveal),
        hideLabel = stringResource(R.string.connectors_token_hide),
        pasteLabel = stringResource(R.string.connectors_token_paste),
        placeholder = stringResource(kind.strings().tokenPlaceholder),
        hint = tokenHint(kind, state, status),
        error =
            if (state.tokenEmpty) stringResource(R.string.connectors_token_error_empty) else null,
        enabled = !state.saving,
        onPaste = handlers.onPaste,
    )
    PrimaryButton(
        label = stringResource(R.string.connectors_test_and_save),
        onClick = handlers.onSave,
        modifier = Modifier.fillMaxWidth(),
        enabled = !state.saving && state.tokenText.isNotBlank(),
        loading = state.saving,
    )
    val name = status.botName
    if (status.configured && name != null) {
        Text(
            text = stringResource(R.string.connectors_connected_as, name),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
}

/** The line under the token field: why Test and save is off, or that a token is saved. */
@Composable
private fun tokenHint(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    status: ConnectorStatus,
): String? =
    when {
        state.tokenText.isNotBlank() -> null
        status.configured -> stringResource(R.string.connectors_token_saved_hint)
        else -> stringResource(kind.strings().tokenNeeded)
    }

/** Pairing: the Pair button, and while a window is open, the code, its countdown, and the line. */
@Composable
internal fun PairSection(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    status: ConnectorStatus,
    handlers: ConnectorHandlers,
) {
    SectionTitle(text = stringResource(R.string.connectors_pair_title))
    Text(
        text = stringResource(R.string.connectors_pair_body),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
    val offer = state.pairing
    val countdown = offer?.let { pairingCountdown(it.openUntilMs, state.nowMs) }
    if (offer != null && countdown != null) {
        PairingCode(kind = kind, code = offer.code, countdown = countdown)
    } else if (state.pairingExpired) {
        Text(
            text = stringResource(R.string.connectors_pair_expired),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
    val canPair = status.configured && !state.busy
    val pairLabel =
        if (offer != null) R.string.connectors_pair_new_code else R.string.connectors_pair_button
    SecondaryButton(
        label = stringResource(pairLabel),
        onClick = handlers.onPair,
        modifier = Modifier.fillMaxWidth(),
        enabled = canPair,
    )
    if (!status.configured) {
        Text(
            text = stringResource(R.string.connectors_pair_needs_token),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}

/** The linked chats, one row each with its Unpair button. */
@Composable
internal fun ChatsSection(
    chats: List<LinkedChat>,
    nowMs: Long,
    busy: Boolean,
    onUnpair: (String) -> Unit,
) {
    SectionTitle(text = stringResource(R.string.connectors_chats_title))
    if (chats.isEmpty()) {
        Text(
            text = stringResource(R.string.connectors_chats_empty),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        return
    }
    ListGroup {
        chats.forEachIndexed { index, chat ->
            if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
            LinkedChatRow(chat = chat, nowMs = nowMs, busy = busy, onUnpair = onUnpair)
        }
    }
}

/** The service switch, with the one-line status under its title. */
@Composable
internal fun ServiceSection(
    kind: ChatConnectorKind,
    status: ConnectorStatus,
    nowMs: Long,
    busy: Boolean,
    onToggle: () -> Unit,
) {
    SectionTitle(text = stringResource(R.string.connectors_service_section))
    ListGroup {
        ListRow(
            title = stringResource(kind.strings().serviceSwitch),
            subtitle = serviceLine(kind = kind, status = status, nowMs = nowMs),
            trailing = {
                Switch(
                    checked = status.serviceOn,
                    onCheckedChange = { onToggle() },
                    enabled = status.configured && !busy,
                )
            },
        )
    }
}

/** Removes the bot. It sits at the bottom of the screen, in the danger color. */
@Composable
internal fun RemoveBotAction(
    busy: Boolean,
    onRemove: () -> Unit,
) {
    DangerButton(
        label = stringResource(R.string.connectors_remove),
        onClick = onRemove,
        modifier = Modifier.fillMaxWidth(),
        icon = TetherIcons.Trash2,
        enabled = !busy,
    )
}

/** The confirmation before the token and the chats are removed. */
@Composable
internal fun RemoveBotSheet(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    handlers: ConnectorHandlers,
) {
    ConfirmDestructiveSheet(
        title = stringResource(R.string.connectors_remove_title),
        body = stringResource(R.string.connectors_remove_body),
        details =
            listOf(
                stringResource(R.string.connectors_remove_detail_gone),
                stringResource(kind.strings().removeKept),
            ),
        confirmLabel = stringResource(R.string.connectors_remove_confirm),
        cancelLabel = stringResource(R.string.settings_cancel),
        busy = state.busy,
        failureText = state.failure?.let { stringResource(it.messageRes(kind)) },
        onConfirm = handlers.onConfirmRemove,
        onDismiss = handlers.onDismissRemove,
    )
}
