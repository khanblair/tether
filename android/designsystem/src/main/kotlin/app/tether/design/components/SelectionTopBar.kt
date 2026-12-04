package app.tether.design.components

import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.tether.design.TetherIcons

/**
 * The top bar of selection mode. A close button replaces the menu or back button, [title] reads
 * "2 selected", and [actions] hold the batch actions. Closing clears the selection. A caller
 * should also clear the selection on Back.
 */
@Composable
fun SelectionTopBar(
    title: String,
    closeDescription: String,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
) {
    TetherTopBar(
        title = title,
        modifier = modifier,
        navigationIcon = {
            TetherIconButton(
                icon = TetherIcons.X,
                contentDescription = closeDescription,
                onClick = onClose,
            )
        },
        actions = actions,
    )
}
