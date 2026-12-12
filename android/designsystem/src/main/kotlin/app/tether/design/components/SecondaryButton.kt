package app.tether.design.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * A neutral outlined pill for an action that stands alone, such as Try again, Cancel while a task
 * runs, or Refresh. It has a hairline border and no fill, so it reads as a button without
 * competing with the one [PrimaryButton] of a screen. Pass `Modifier.fillMaxWidth()` inside a
 * card or sheet. Use [TetherTextButton] instead for a link in a top bar, a toolbar, or a row, and
 * for Cancel beside a confirm button.
 */
@Composable
fun SecondaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
) {
    val colors = TetherTheme.colors
    OutlinedButton(
        onClick = onClick,
        modifier = modifier.heightIn(min = TetherSize.touchMin),
        enabled = enabled,
        shape = RoundedCornerShape(TetherRadius.full),
        border =
            BorderStroke(
                width = TetherBorder.input,
                color = if (enabled) colors.lineInput else colors.line,
            ),
        colors =
            ButtonDefaults.outlinedButtonColors(
                contentColor = colors.text,
                disabledContentColor = colors.textDisabled,
            ),
    ) {
        ButtonContent(
            label = label,
            icon = icon,
            tint = if (enabled) colors.text else colors.textDisabled,
        )
    }
}

/** The optional leading icon and the label of a pill button, centered as one group. */
@Composable
internal fun ButtonContent(
    label: String,
    icon: ImageVector?,
    tint: Color,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) {
            TetherIcon(
                icon = icon,
                contentDescription = null,
                tint = tint,
                size = TetherSize.iconXs,
            )
            Spacer(Modifier.width(TetherSpace.space2))
        }
        Text(text = label, style = MaterialTheme.typography.labelLarge)
    }
}
