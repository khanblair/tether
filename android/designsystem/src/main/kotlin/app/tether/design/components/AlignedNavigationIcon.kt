package app.tether.design.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.tether.design.tokens.TetherSpace

/**
 * Places the navigation icon of a top bar so its visible edge lines up with the screen padding.
 * A 24 dp icon draws its lines about 4 dp inside its box, so the button moves 4 dp toward the
 * edge. The touch target stays on screen and keeps its full size.
 */
@Composable
internal fun AlignedNavigationIcon(icon: @Composable () -> Unit) {
    Box(modifier = Modifier.offset(x = -TetherSpace.space1)) { icon() }
}
