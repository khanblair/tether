package app.tether.design.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The body of a start screen that has nothing in it yet: one calm [greeting] and a few
 * [suggestions] as chips under it. A tap on a chip calls [onSuggestion] with its text, and the
 * screen puts that text in its composer for the person to edit and send. The block is centered and
 * never wider than [TetherSize.transcriptMax]. It holds no state, so the screen decides the words.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun GreetingBlock(
    greeting: String,
    suggestions: List<String>,
    onSuggestion: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .widthIn(max = TetherSize.transcriptMax)
                .fillMaxWidth()
                .padding(horizontal = TetherSpace.space4),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space5),
    ) {
        Text(
            text = greeting,
            style = MaterialTheme.typography.titleLarge,
            color = TetherTheme.colors.text,
            textAlign = TextAlign.Center,
            modifier = Modifier.semantics { heading() },
        )
        FlowRow(
            horizontalArrangement =
                Arrangement.spacedBy(TetherSpace.space2, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            suggestions.forEach { text ->
                TetherChip(label = text, onClick = { onSuggestion(text) })
            }
        }
    }
}
