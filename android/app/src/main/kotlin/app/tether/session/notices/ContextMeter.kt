package app.tether.session.notices

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSpace

/**
 * The context use of the session, as a percentage in the status line. The tone follows the
 * [contextBand]: neutral, warning, then danger, and the number is always shown. A tap calls
 * [onOpenBreakdown] when it is set. Without it the text is not tappable. [inDanger] draws the
 * text in the danger tone for the Bypass line.
 */
@Composable
fun ContextMeter(
    percent: Int?,
    contextTokens: Long,
    modifier: Modifier = Modifier,
    onOpenBreakdown: (() -> Unit)? = null,
    inDanger: Boolean = false,
) {
    val band = percent?.let(::contextBand)
    val tone =
        if (inDanger) {
            TetherTheme.colors.danger
        } else {
            if (band == null) TetherTheme.colors.text3 else bandColor(band)
        }
    val text = contextText(percent, contextTokens, band)
    val description = contextDescription(percent, contextTokens)
    val tap =
        if (onOpenBreakdown == null) {
            Modifier
        } else {
            Modifier
                .minimumInteractiveComponentSize()
                .clickable(
                    role = Role.Button,
                    onClickLabel = description,
                    onClick = onOpenBreakdown,
                ).semantics { contentDescription = description }
        }
    Row(
        modifier = modifier.then(tap).padding(horizontal = TetherSpace.space1),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = tone,
            fontWeight = if (inDanger) FontWeight.Medium else null,
        )
    }
}

@Composable
private fun contextText(
    percent: Int?,
    contextTokens: Long,
    band: ContextBand?,
): String =
    when {
        percent == null ->
            pluralStringResource(
                R.plurals.composer_context_tokens,
                contextTokens.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt(),
                contextTokens,
            )
        band == ContextBand.Danger ->
            stringResource(R.string.notices_context_danger_label, percent)
        else -> stringResource(R.string.notices_context_label, percent)
    }

@Composable
private fun contextDescription(
    percent: Int?,
    contextTokens: Long,
): String =
    percent?.let { stringResource(R.string.notices_context_description, it) }
        ?: pluralStringResource(
            R.plurals.composer_context_tokens,
            contextTokens.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt(),
            contextTokens,
        )

/** The text color for a context band. Warning and danger text stays readable on the surface. */
@Composable
private fun bandColor(band: ContextBand): Color =
    when (band) {
        ContextBand.Neutral -> TetherTheme.colors.text3
        ContextBand.Warning -> TetherTheme.colors.warning
        ContextBand.Danger -> TetherTheme.colors.danger
    }
