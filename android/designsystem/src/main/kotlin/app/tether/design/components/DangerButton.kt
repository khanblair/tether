package app.tether.design.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize

/**
 * A pill for a destructive action. By default it is outlined in the danger color with no fill,
 * for the entry point of a delete or removal (Delete task, Remove server, Sign out). With
 * [filled] it is a solid danger pill, only for the final confirm in a confirmation sheet or
 * dialog. Use a [TetherTextButton] with `TextButtonTone.Danger` for a destructive action inside a
 * dense row or toolbar.
 */
@Composable
fun DangerButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    filled: Boolean = false,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherRadius.full)
    val sized = modifier.heightIn(min = TetherSize.touchMin)
    if (filled) {
        Button(
            onClick = onClick,
            modifier = sized,
            enabled = enabled,
            shape = shape,
            colors =
                ButtonDefaults.buttonColors(
                    containerColor = colors.danger,
                    contentColor = colors.surface,
                    disabledContainerColor = colors.surfaceSunken,
                    disabledContentColor = colors.textDisabled,
                ),
        ) {
            ButtonContent(
                label = label,
                icon = icon,
                tint = if (enabled) colors.surface else colors.textDisabled,
            )
        }
    } else {
        OutlinedButton(
            onClick = onClick,
            modifier = sized,
            enabled = enabled,
            shape = shape,
            border =
                BorderStroke(
                    width = TetherBorder.input,
                    color = if (enabled) colors.danger else colors.line,
                ),
            colors =
                ButtonDefaults.outlinedButtonColors(
                    contentColor = colors.danger,
                    disabledContentColor = colors.textDisabled,
                ),
        ) {
            ButtonContent(
                label = label,
                icon = icon,
                tint = if (enabled) colors.danger else colors.textDisabled,
            )
        }
    }
}
