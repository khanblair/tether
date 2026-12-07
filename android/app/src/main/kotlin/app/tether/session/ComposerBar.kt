package app.tether.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.tether.R
import app.tether.design.TetherInputIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

// The send disc is 40 dp inside a 48 dp touch target. No token has that size yet (see the report).
private val SEND_DISC = 40.dp

/**
 * The end of the composer row: voice, then send or stop. The plus button and the field sit before
 * it in the same row, so every composer is one line, like the Claude app. The mode and the model
 * are changed in the session menu, not here.
 */
@Composable
internal fun ComposerBar(
    running: Boolean,
    canSend: Boolean,
    onVoice: () -> Unit,
    onStop: () -> Unit,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        TetherIconButton(
            icon = TetherInputIcons.Mic,
            contentDescription = stringResource(R.string.composer_voice_input),
            onClick = onVoice,
        )
        if (running) {
            SendDisc(
                icon = TetherInputIcons.Square,
                description = stringResource(R.string.composer_stop),
                background = TetherTheme.colors.text,
                tint = TetherTheme.colors.bg,
                enabled = true,
                onClick = onStop,
            )
        } else {
            val colors = TetherTheme.colors
            SendDisc(
                icon = TetherInputIcons.ArrowUp,
                description = stringResource(R.string.composer_send),
                background = if (canSend) colors.accent else colors.surfaceSunken,
                tint = if (canSend) colors.onAccent else colors.textDisabled,
                enabled = canSend,
                onClick = onSend,
            )
        }
    }
}

/** A 40 dp filled disc with an icon, inside a 48 dp touch target. */
@Suppress("LongParameterList")
@Composable
private fun SendDisc(
    icon: ImageVector,
    description: String,
    background: Color,
    tint: Color,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    IconButton(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.size(TetherSize.touchMin),
    ) {
        Box(
            modifier = Modifier.size(SEND_DISC).clip(CircleShape).background(background),
            contentAlignment = Alignment.Center,
        ) {
            TetherIcon(
                icon = icon,
                contentDescription = description,
                tint = tint,
                size = TetherSize.iconS,
            )
        }
    }
}
