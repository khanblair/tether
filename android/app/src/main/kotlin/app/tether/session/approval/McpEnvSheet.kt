package app.tether.session.approval

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecretField
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.AgentLoopFailure

/**
 * The sheet where the person types the secret values for a local MCP server the agent wants to
 * add. [command] is the exact command line the core will run, shown in full. [names] are the
 * environment names from that command. [onConfirm] receives one value per name. The typed values
 * stay in this sheet only: they leave memory when the sheet closes, and the agent never sees them.
 */
@Composable
fun McpEnvSheet(
    command: String,
    names: List<String>,
    busy: Boolean,
    failure: AgentLoopFailure?,
    onConfirm: (Map<String, String>) -> Unit,
    onCancel: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.approval_mcp_env_title), onDismiss = onCancel) {
        McpEnvContent(
            command = command,
            names = names,
            busy = busy,
            failure = failure,
            onConfirm = onConfirm,
            onCancel = onCancel,
        )
    }
}

/** The body of [McpEnvSheet], without the sheet, so it can be previewed. */
@Composable
internal fun McpEnvContent(
    command: String,
    names: List<String>,
    busy: Boolean,
    failure: AgentLoopFailure?,
    onConfirm: (Map<String, String>) -> Unit,
    onCancel: () -> Unit,
) {
    // One state per approval, so the values of one call never carry over to the next.
    key(command) {
        val values = remember { mutableStateMapOf<String, String>() }
        val revealed = remember { mutableStateMapOf<String, Boolean>() }
        val complete = names.all { !values[it].isNullOrEmpty() }
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.approval_mcp_env_intro),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
            Text(
                text = command,
                style = TetherTheme.mono,
                color = TetherTheme.colors.text,
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .background(TetherTheme.colors.codeBg, RoundedCornerShape(TetherRadius.sm))
                        .padding(TetherSpace.space2),
            )
            names.forEach { name ->
                SecretField(
                    value = values[name].orEmpty(),
                    onValueChange = { values[name] = it },
                    label = name,
                    revealed = revealed[name] == true,
                    onToggleReveal = { revealed[name] = revealed[name] != true },
                    revealLabel = stringResource(R.string.mcp_add_reveal),
                    hideLabel = stringResource(R.string.mcp_add_hide),
                    pasteLabel = stringResource(R.string.mcp_add_paste),
                    enabled = !busy,
                )
            }
            if (failure != null) {
                InlineBanner(text = stringResource(failure.messageRes()), tone = BannerTone.Danger)
            }
            PrimaryButton(
                label = stringResource(R.string.approval_mcp_env_submit),
                onClick = { onConfirm(names.associateWith { values[it].orEmpty() }) },
                modifier = Modifier.fillMaxWidth(),
                enabled = complete && !busy,
                loading = busy,
            )
            TetherTextButton(
                label = stringResource(R.string.approval_mcp_env_cancel),
                onClick = onCancel,
                modifier = Modifier.fillMaxWidth(),
                enabled = !busy,
            )
        }
    }
}
