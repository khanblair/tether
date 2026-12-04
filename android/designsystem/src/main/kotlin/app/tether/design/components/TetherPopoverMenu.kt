package app.tether.design.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tether.design.Check
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherElevation
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace

/**
 * A small menu that opens at the button that owns it: the three-dot menu, a filter menu. Use it
 * for a short list of actions or choices. A form or a choice that needs an explanation opens a
 * sheet instead. Put [TetherPopoverItem] and [TetherPopoverDivider] in [content]. Destructive
 * items come last, after a divider.
 */
@Composable
fun TetherPopoverMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        modifier = modifier,
        shape = RoundedCornerShape(TetherRadius.md),
        containerColor = TetherTheme.colors.surfaceRaised,
        tonalElevation = TetherElevation.level1,
        shadowElevation = TetherElevation.level2,
        content = content,
    )
}

/**
 * One row of a [TetherPopoverMenu]. [danger] draws the label and icon in the danger color.
 * [selected] adds a check at the end, for a menu that picks one value. A disabled row can give
 * its reason in [supportingText], so the reason is never hidden.
 */
@Composable
fun TetherPopoverItem(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    danger: Boolean = false,
    selected: Boolean = false,
    supportingText: String? = null,
) {
    val color = if (danger) TetherTheme.colors.danger else TetherTheme.colors.text
    DropdownMenuItem(
        text = {
            Column {
                Text(
                    text = label,
                    style = MaterialTheme.typography.bodyLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (supportingText != null) {
                    Text(
                        text = supportingText,
                        style = MaterialTheme.typography.labelSmall,
                        color = TetherTheme.colors.text3,
                        modifier = Modifier.padding(top = TetherSpace.space0_5),
                    )
                }
            }
        },
        onClick = onClick,
        modifier =
            modifier.semantics {
                role = Role.Button
                this.selected = selected
            },
        leadingIcon =
            icon?.let {
                {
                    TetherIcon(
                        icon = it,
                        contentDescription = null,
                        tint = if (enabled) color else TetherTheme.colors.textDisabled,
                    )
                }
            },
        trailingIcon =
            if (selected) {
                {
                    TetherIcon(
                        icon = TetherIcons.Check,
                        contentDescription = null,
                        tint = TetherTheme.colors.accentInk,
                    )
                }
            } else {
                null
            },
        enabled = enabled,
    )
}

/** A hairline between two groups of items in a [TetherPopoverMenu]. */
@Composable
fun TetherPopoverDivider() {
    HorizontalDivider(
        modifier = Modifier.padding(vertical = TetherSpace.space1),
        thickness = TetherBorder.hairline,
        color = TetherTheme.colors.line,
    )
}
