package app.tether.settings.mcp

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone

/** The explicit confirmation before the core runs a stdio command. */
@Composable
internal fun McpCommandConfirmationDialog(
    command: String,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text(stringResource(R.string.mcp_stdio_confirmation_title)) },
        text = {
            Column {
                Text(
                    text = command,
                    style = TetherTheme.mono,
                    color = TetherTheme.colors.text,
                )
                Text(stringResource(R.string.mcp_stdio_confirmation_body))
            }
        },
        confirmButton = {
            PrimaryButton(
                label = stringResource(R.string.mcp_stdio_run),
                onClick = onConfirm,
            )
        },
        dismissButton = {
            TetherTextButton(
                label = stringResource(R.string.mcp_stdio_cancel),
                onClick = onCancel,
                tone = TextButtonTone.Neutral,
            )
        },
    )
}
