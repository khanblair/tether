package app.tether.design.components

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherElevation

/**
 * The one round create button of a list screen, bottom right, in the thumb zone. [contentDescription]
 * names what it creates, for example "New session". It is the screen's primary action, so it uses
 * the accent. Use a specific [icon] where one exists; the composer's plus means "add to message".
 */
@Composable
fun TetherCreateButton(
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector = TetherIcons.Plus,
) {
    FloatingActionButton(
        onClick = onClick,
        modifier = modifier,
        shape = CircleShape,
        containerColor = TetherTheme.colors.accent,
        contentColor = TetherTheme.colors.onAccent,
        elevation =
            FloatingActionButtonDefaults.elevation(
                defaultElevation = TetherElevation.level2,
                pressedElevation = TetherElevation.level2,
                focusedElevation = TetherElevation.level2,
                hoveredElevation = TetherElevation.level2,
            ),
    ) {
        TetherIcon(
            icon = icon,
            contentDescription = contentDescription,
            tint = TetherTheme.colors.onAccent,
        )
    }
}
