package app.tether.settings.connectors

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace
import app.tether.storage.ConfirmDestructiveSheet

/** The unavailable state: one plain line and no button. */
@Composable
internal fun GoogleUnavailable() {
    Text(
        text = stringResource(R.string.google_unavailable),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
}

/** What Tether can reach in Drive, in plain text. Shown in every signed-in or signed-out state. */
@Composable
internal fun GoogleScopeNote() {
    Text(
        text = stringResource(R.string.google_scope_note),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
}

/** The signed-out state: the scope note, the reason of the last attempt, and Sign in. */
@Composable
internal fun GoogleSignedOut(
    notice: GoogleNotice?,
    onSignIn: () -> Unit,
) {
    SectionTitle(text = stringResource(R.string.google_section))
    GoogleScopeNote()
    notice?.let {
        InlineBanner(text = stringResource(it.messageRes()), tone = BannerTone.Danger)
    }
    PrimaryButton(
        label = stringResource(R.string.google_sign_in),
        onClick = onSignIn,
        modifier = Modifier.fillMaxWidth(),
    )
}

/**
 * The device sign-in: the code in large monospace text, the page to open, a button that opens
 * it, the waiting line, and Cancel. The code is plain text, so it is not copied by accident.
 */
@Composable
internal fun GoogleSigningIn(
    code: GoogleCode,
    onCancel: () -> Unit,
) {
    val uriHandler = LocalUriHandler.current
    SectionTitle(text = stringResource(R.string.google_section))
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        Text(
            text = stringResource(R.string.google_code_intro),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text,
        )
        Text(
            text = code.userCode,
            style =
                MaterialTheme.typography.headlineSmall.copy(
                    fontFamily = TetherTheme.mono.fontFamily,
                ),
            color = TetherTheme.colors.text,
        )
        Text(
            text = code.verificationUrl,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
    PrimaryButton(
        label = stringResource(R.string.google_open_page),
        onClick = { runCatching { uriHandler.openUri(code.verificationUrl) } },
        modifier = Modifier.fillMaxWidth(),
    )
    Text(
        text = stringResource(R.string.google_code_waiting),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
    TetherTextButton(
        label = stringResource(R.string.google_cancel),
        onClick = onCancel,
    )
}

/**
 * The signed-in state: the account row, the scope note, the notice when one is due, and
 * Disconnect in the danger color at the bottom.
 */
@Composable
internal fun GoogleSignedIn(
    account: String?,
    notice: GoogleNotice?,
    onDisconnect: () -> Unit,
) {
    val title =
        if (account != null) {
            stringResource(R.string.google_signed_in_as, account)
        } else {
            stringResource(R.string.google_signed_in)
        }
    SectionTitle(text = stringResource(R.string.google_section))
    ListGroup {
        ListRow(title = title)
    }
    GoogleScopeNote()
    notice?.let {
        InlineBanner(text = stringResource(it.messageRes()), tone = BannerTone.Danger)
    }
    TetherTextButton(
        label = stringResource(R.string.google_disconnect),
        onClick = onDisconnect,
        tone = TextButtonTone.Danger,
        icon = TetherIcons.Trash2,
    )
}

/** The confirmation before the account is signed out. Nothing is removed from Drive. */
@Composable
internal fun GoogleDisconnectSheet(
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    ConfirmDestructiveSheet(
        title = stringResource(R.string.google_disconnect_title),
        body = stringResource(R.string.google_disconnect_detail),
        details = emptyList(),
        confirmLabel = stringResource(R.string.google_disconnect),
        cancelLabel = stringResource(R.string.settings_cancel),
        busy = false,
        failureText = null,
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}
