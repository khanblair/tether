package app.tether.design.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The body of a screen that has nothing in it yet: one calm [greeting], then an optional [body]
 * that says what to do, then a few [suggestions]. The greeting and the hint are centered. Each
 * suggestion is a full-width tonal row with its text at the start, so the rows share one left
 * edge and one width whatever their length. A tap on a row calls [onSuggestion] with its text, and
 * the screen puts that text in its composer for the person to edit and send. A list screen has no
 * composer, so it passes no suggestions. The block is never wider than
 * [TetherSize.transcriptMax]. It holds no state, so the screen decides the words. The block pads
 * its own sides by [sidePadding]. A screen that already pads its content passes zero, so the rows
 * line up with the cards above them.
 */
@Composable
fun GreetingBlock(
    greeting: String,
    modifier: Modifier = Modifier,
    body: String? = null,
    suggestions: List<String> = emptyList(),
    onSuggestion: (String) -> Unit = {},
    sidePadding: Dp = TetherSpace.space4,
) {
    Column(
        modifier =
            modifier
                .widthIn(max = TetherSize.transcriptMax)
                .fillMaxWidth()
                .padding(horizontal = sidePadding),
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
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
            ) {
                suggestions.forEach { text ->
                    SuggestionRow(text = text, onClick = { onSuggestion(text) })
                }
            }
        }
    }
}

/** One suggestion: a tonal row with no outline, a 48 dp touch target, and the text at the start. */
@Composable
private fun SuggestionRow(
    text: String,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(TetherRadius.md)
    Box(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .clip(shape)
                .background(TetherTheme.colors.surfaceSunken)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text,
        )
    }
}
