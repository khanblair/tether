package app.tether.settings.mcp

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SecretField
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.settings.github.copyToClipboard

/** The redirect address the person registers at the login service. It is a loopback address. */
internal const val MCP_SIGNIN_REDIRECT_URI = "http://127.0.0.1/callback"

/**
 * The sheet that asks for a client ID when the login service at [host] does not register apps by
 * itself. The client secret is kept only in this sheet's memory and is never saved.
 */
@Composable
fun McpClientIdSheet(
    host: String,
    onSubmit: (clientId: String, clientSecret: String?) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.mcp_signin_client_title), onDismiss = onDismiss) {
        McpClientIdForm(host = host, onSubmit = onSubmit, onCancel = onDismiss)
    }
}

/**
 * The sheet body: the reason, the redirect address with Copy, the client ID and secret fields,
 * then Continue and Cancel. Continue stays off until a client ID is typed.
 */
@Composable
internal fun McpClientIdForm(
    host: String,
    onSubmit: (clientId: String, clientSecret: String?) -> Unit,
    onCancel: () -> Unit,
) {
    var clientId by remember { mutableStateOf("") }
    // Kept in memory only: `remember`, not `rememberSaveable`, so it never reaches saved state.
    var clientSecret by remember { mutableStateOf("") }
    var secretRevealed by remember { mutableStateOf(false) }
    Column(
        modifier =
            Modifier
                .verticalScroll(rememberScrollState())
                .padding(horizontal = TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        Text(
            text = stringResource(R.string.mcp_signin_client_body, host),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
        RedirectAddress()
        ClientIdFields(
            clientId = clientId,
            onClientIdChange = { clientId = it },
            clientSecret = clientSecret,
            onClientSecretChange = { clientSecret = it },
            secretRevealed = secretRevealed,
            onToggleReveal = { secretRevealed = !secretRevealed },
        )
        PrimaryButton(
            label = stringResource(R.string.mcp_signin_continue),
            onClick = {
                onSubmit(clientId.trim(), clientSecret.trim().ifEmpty { null })
            },
            modifier = Modifier.fillMaxWidth(),
            enabled = clientId.isNotBlank(),
        )
        TetherTextButton(
            label = stringResource(R.string.mcp_signin_cancel),
            onClick = onCancel,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** The redirect address in the mono face on a sunken box, with a Copy button under it. */
@Composable
private fun RedirectAddress() {
    val context: Context = LocalContext.current
    var copied by remember { mutableStateOf(false) }
    Text(
        text = stringResource(R.string.mcp_signin_redirect_label),
        style = MaterialTheme.typography.labelLarge,
        color = TetherTheme.colors.text,
    )
    Text(
        text = MCP_SIGNIN_REDIRECT_URI,
        style = TetherTheme.mono,
        color = TetherTheme.colors.text,
        modifier =
            Modifier
                .fillMaxWidth()
                .background(TetherTheme.colors.surfaceSunken, RoundedCornerShape(TetherRadius.md))
                .padding(TetherSpace.space3),
    )
    SecondaryButton(
        label =
            stringResource(
                if (copied) R.string.mcp_signin_copied else R.string.mcp_signin_copy,
            ),
        onClick = {
            copyToClipboard(context, MCP_SIGNIN_REDIRECT_URI)
            copied = true
        },
        modifier = Modifier.fillMaxWidth(),
    )
}

/**
 * The client ID field and the optional secret field. The secret is a password field with a show
 * and hide control, and it has no autocorrect, no autofill, and no spell check.
 */
@Composable
private fun ClientIdFields(
    clientId: String,
    onClientIdChange: (String) -> Unit,
    clientSecret: String,
    onClientSecretChange: (String) -> Unit,
    secretRevealed: Boolean,
    onToggleReveal: () -> Unit,
) {
    TetherTextField(
        value = clientId,
        onValueChange = onClientIdChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.mcp_signin_client_id_label)) },
        supportingText = { Text(stringResource(R.string.mcp_signin_client_id_rule)) },
        singleLine = true,
        textStyle = TetherTheme.mono,
        keyboardOptions =
            KeyboardOptions(
                capitalization = KeyboardCapitalization.None,
                keyboardType = KeyboardType.Ascii,
                autoCorrectEnabled = false,
            ),
    )
    SecretField(
        value = clientSecret,
        onValueChange = onClientSecretChange,
        label = stringResource(R.string.mcp_signin_secret_label),
        revealed = secretRevealed,
        onToggleReveal = onToggleReveal,
        revealLabel = stringResource(R.string.mcp_add_reveal),
        hideLabel = stringResource(R.string.mcp_add_hide),
        pasteLabel = stringResource(R.string.mcp_add_paste),
        hint = stringResource(R.string.mcp_signin_secret_hint),
    )
}
