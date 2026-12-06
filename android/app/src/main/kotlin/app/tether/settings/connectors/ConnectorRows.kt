package app.tether.settings.connectors

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.home.relativeTime
import app.tether.home.text

/**
 * One linked chat: its name, when it was paired, and an Unpair button. The button's description
 * names the chat, so TalkBack says which chat it unpairs. The row is not a ListRow, because a
 * ListRow merges its children and would hide the button from TalkBack.
 */
@Composable
internal fun LinkedChatRow(
    chat: LinkedChat,
    nowMs: Long,
    busy: Boolean,
    onUnpair: (String) -> Unit,
) {
    val paired =
        stringResource(
            R.string.connectors_chat_paired,
            relativeTime(nowMs, chat.pairedAtMs).text(),
        )
    val unpairDescription = stringResource(R.string.connectors_unpair_chat, chat.label)
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.topBar)
                .padding(start = TetherSpace.space4, end = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = chat.label,
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text,
            )
            Text(
                text = paired,
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        }
        TetherTextButton(
            label = stringResource(R.string.connectors_unpair),
            onClick = { onUnpair(chat.chatId) },
            modifier = Modifier.semantics { contentDescription = unpairDescription },
            enabled = !busy,
        )
    }
}

/**
 * The six-digit code, its countdown, and the line that tells the person what to send. The code is
 * plain text, not selectable, so it is not copied by accident.
 */
@Composable
internal fun PairingCode(
    kind: ChatConnectorKind,
    code: String,
    countdown: String,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        Text(
            text = code,
            style =
                MaterialTheme.typography.headlineSmall.copy(
                    fontFamily = TetherTheme.mono.fontFamily,
                ),
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(kind.strings().pairSend, code),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.connectors_pair_expires, countdown),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}
