package app.tether.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace

/** The one-time project skill trust prompt. Dismissing it does not persist a decision. */
@Composable
internal fun ProjectTrustPrompt(
    skillNames: List<String>,
    onTrust: () -> Unit,
    onNotNow: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onNotNow,
        title = { Text(stringResource(R.string.project_trust_title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
                Text(stringResource(R.string.project_trust_body))
                Text(
                    text = stringResource(R.string.project_trust_names),
                    color = TetherTheme.colors.text2,
                )
                skillNames.forEach { name ->
                    Text(
                        text = name,
                        style = TetherTheme.monoSmall,
                        color = TetherTheme.colors.text,
                        modifier = Modifier.padding(start = TetherSpace.space2),
                    )
                }
            }
        },
        confirmButton = {
            PrimaryButton(
                label = stringResource(R.string.project_trust_trust),
                onClick = onTrust,
            )
        },
        dismissButton = {
            TetherTextButton(
                label = stringResource(R.string.project_trust_not_now),
                onClick = onNotNow,
            )
        },
    )
}
