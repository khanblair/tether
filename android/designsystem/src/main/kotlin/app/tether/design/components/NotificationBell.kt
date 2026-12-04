package app.tether.design.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.tether.design.TetherIcons

/**
 * The notification bell in a top bar. When [hasAttention] is true, an accent dot with a bg ring
 * sits at its top right. The dot is decorative, so [contentDescription] carries the count.
 */
@Composable
fun NotificationBell(
    hasAttention: Boolean,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AttentionIconButton(
        icon = TetherIcons.Bell,
        hasAttention = hasAttention,
        contentDescription = contentDescription,
        onClick = onClick,
        modifier = modifier,
    )
}
