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
 * The sheet where the person types the secret values for an MCP server the agent wants to add or
 * change. [target] is the exact text of the call, shown in full. [slots] are the values to type,
 * one field each. [onConfirm] receives one value per slot name. The typed values stay in this
 * sheet only: they leave memory when the sheet closes, and the agent never sees them.
 */
@Composable
internal fun McpEnvSheet(
    target: String,
    slots: List<McpSecretSlot>,
    busy: Boolean,
    failure: AgentLoopFailure?,
    onConfirm: (Map<String, String>) -> Unit,
    onCancel: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.approval_mcp_env_title), onDismiss = onCancel) {
        McpEnvContent(
            target = target,
            slots = slots,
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
    target: String,
    slots: List<McpSecretSlot>,
    busy: Boolean,
    failure: AgentLoopFailure?,
    onConfirm: (Map<String, String>) -> Unit,
    onCancel: () -> Unit,
) {
    // One state per approval, so the values of one call never carry over to the next.
    key(target) {
        val values = remember { mutableStateMapOf<String, String>() }
        val revealed = remember { mutableStateMapOf<String, Boolean>() }
        val complete = slots.all { !values[it.name].isNullOrEmpty() }
        val host = mcpTargetHost(target)
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.approval_mcp_env_intro),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
            if (host != null) {
                Text(
                    text = stringResource(R.string.approval_mcp_env_host, host),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
            Text(
                text = target,
                style = TetherTheme.mono,
                color = TetherTheme.colors.text,
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .background(TetherTheme.colors.codeBg, RoundedCornerShape(TetherRadius.sm))
                        .padding(TetherSpace.space2),
            )
            slots.forEach { slot ->
                Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
                    SecretField(
                        value = values[slot.name].orEmpty(),
                        onValueChange = { values[slot.name] = it },
                        label = slot.name,
                        revealed = revealed[slot.name] == true,
                        onToggleReveal = { revealed[slot.name] = revealed[slot.name] != true },
                        revealLabel = stringResource(R.string.mcp_add_reveal),
                        hideLabel = stringResource(R.string.mcp_add_hide),
                        pasteLabel = stringResource(R.string.mcp_add_paste),
                        enabled = !busy,
                    )
                    if (slot.detail.isNotEmpty()) {
                        Text(
                            text = slot.detail,
                            style = MaterialTheme.typography.bodySmall,
                            color = TetherTheme.colors.text3,
                        )
                    }
                }
            }
            if (failure != null) {
                InlineBanner(text = stringResource(failure.messageRes()), tone = BannerTone.Danger)
            }
            PrimaryButton(
                label = stringResource(R.string.approval_mcp_env_submit),
                onClick = { onConfirm(slots.associate { it.name to values[it.name].orEmpty() }) },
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
