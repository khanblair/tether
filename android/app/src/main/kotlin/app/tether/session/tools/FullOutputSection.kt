package app.tether.session.tools

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** The output body and the shared controls for an offloaded full output. */
@Composable
internal fun FullOutputSection(
    output: String,
    fullOutput: FullOutputState,
    onLoadFullOutput: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
    content: @Composable (String) -> Unit,
) {
    val loaded = fullOutput as? FullOutputState.Loaded
    Column(modifier = modifier.toolBodyPadding()) {
        if (loaded?.truncated == true) {
            Text(
                text = stringResource(R.string.tools_full_output_capped),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text3,
                modifier = Modifier.padding(bottom = TetherSpace.space1),
            )
        }
        content(loaded?.text ?: output)
        FullOutputActions(
            output = output,
            fullOutput = fullOutput,
            onLoadFullOutput = onLoadFullOutput,
        )
    }
}

/** The load control for a stored full output, and its failure note. */
@Composable
private fun FullOutputActions(
    output: String,
    fullOutput: FullOutputState,
    onLoadFullOutput: ((String) -> Unit)?,
) {
    val load = onLoadFullOutput ?: return
    val blobId = loadableFullOutputBlobId(output, load) ?: return
    when (fullOutput) {
        FullOutputState.Idle -> LoadFullOutputButton(blobId, load)
        FullOutputState.Loading -> LoadingFullOutput()
        FullOutputState.Failed -> {
            Text(
                text = stringResource(R.string.tools_full_output_failed),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.danger,
            )
            LoadFullOutputButton(blobId, load)
        }
        is FullOutputState.Loaded -> Unit
    }
}

@Composable
private fun LoadFullOutputButton(
    blobId: String,
    onLoadFullOutput: (String) -> Unit,
) {
    TetherTextButton(
        label = stringResource(R.string.tools_load_full_output),
        onClick = { onLoadFullOutput(blobId) },
    )
}

@Composable
private fun LoadingFullOutput() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        CircularProgressIndicator(
            modifier = Modifier.size(TetherSize.iconS),
            color = TetherTheme.colors.text2,
        )
        Spacer(Modifier.width(TetherSpace.space2))
        Text(
            text = stringResource(R.string.tools_load_full_output),
            style = MaterialTheme.typography.labelLarge,
            color = TetherTheme.colors.text2,
        )
    }
}
