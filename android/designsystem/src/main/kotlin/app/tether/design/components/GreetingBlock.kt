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
 * The body of a screen that has nothing in it yet: one calm [greeting], then an optional [body]
 * that says what to do, then a few [suggestions] as chips. A tap on a chip calls [onSuggestion]
 * with its text, and the screen puts that text in its composer for the person to edit and send. A
 * list screen has no composer, so it passes no suggestions. The block is centered and never wider
 * than [TetherSize.transcriptMax]. It holds no state, so the screen decides the words.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun GreetingBlock(
    greeting: String,
    modifier: Modifier = Modifier,
    body: String? = null,
    suggestions: List<String> = emptyList(),
    onSuggestion: (String) -> Unit = {},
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
        if (body != null) {
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
                textAlign = TextAlign.Center,
            )
        }
        if (suggestions.isNotEmpty()) {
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
}
