package app.tether.artifacts

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace
import app.tether.greeting.Suggestion
import app.tether.session.Composer
import app.tether.session.FirstMessage

/** A message that did not start, handed back to the composer. [version] re-keys it. */
private data class GivenBack(
    val text: String,
    val version: Int,
)

/**
 * The prompt box at the bottom of the artifact library. A format chip sits above the real session
 * composer. The person can change the format at any time before a message is sent; after that the
 * artifact keeps its format. [onStart] gets the format, the first message, and a callback to run
 * when nothing started, so the text goes back into the composer. A new [suggestion] puts its
 * text in the composer.
 */
@Composable
fun ArtifactPromptBox(
    format: ArtifactFormat,
    onFormatChange: (ArtifactFormat) -> Unit,
    onStart: (ArtifactFormat, FirstMessage, () -> Unit) -> Unit,
    suggestion: Suggestion = Suggestion(""),
) {
    var givenBack by remember { mutableStateOf(GivenBack("", 0)) }
    LaunchedEffect(suggestion.version) {
        if (suggestion.version > 0) givenBack = GivenBack(suggestion.text, givenBack.version + 1)
    }
    var formatOpen by rememberSaveable { mutableStateOf(false) }
    val send: (FirstMessage) -> Unit = { message ->
        onStart(format, message) {
            givenBack = GivenBack(message.text, givenBack.version + 1)
        }
    }
    Column(modifier = Modifier.windowInsetsPadding(WindowInsets.navigationBars)) {
        Row(modifier = Modifier.padding(horizontal = TetherSpace.space3)) {
            TetherChip(
                label = stringResource(format.labelRes()),
                leadingIcon = format.icon(),
                trailingChevron = true,
                onClick = { formatOpen = true },
            )
        }
        key(givenBack.version) {
            Composer(
                running = false,
                onSend = { text -> send(FirstMessage(text)) },
                onSendImages = { text, images -> send(FirstMessage(text, images)) },
                supportsImages = true,
                onStop = {},
                sendBlocked = false,
                initialDraft = givenBack.text.ifEmpty { null },
                inSession = false,
                hintRes = R.string.artifact_agent_hint,
            )
        }
    }
    if (formatOpen) {
        ArtifactFormatSheet(
            selected = format,
            onSelect = { picked ->
                formatOpen = false
                onFormatChange(picked)
            },
            onDismiss = { formatOpen = false },
        )
    }
}
