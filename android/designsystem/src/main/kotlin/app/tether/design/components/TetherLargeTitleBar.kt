package app.tether.design.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSpace

/**
 * The header of a list or settings screen: the buttons in one row, then the title on its own line
 * below. The title never competes with the buttons for room, so it is not cut short. The
 * navigation slot holds the menu button on a top-level screen or the back button on a leaf screen.
 * At most two buttons and an overflow go in [actions].
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TetherLargeTitleBar(
    title: String,
    modifier: Modifier = Modifier,
    navigationIcon: @Composable () -> Unit = {},
    actions: @Composable RowScope.() -> Unit = {},
) {
    Column(modifier = modifier.fillMaxWidth()) {
        TopAppBar(
            title = {},
            navigationIcon = { AlignedNavigationIcon(navigationIcon) },
            actions = actions,
            colors =
                TopAppBarDefaults.topAppBarColors(
                    containerColor = TetherTheme.colors.bg,
                    navigationIconContentColor = TetherTheme.colors.text2,
                    actionIconContentColor = TetherTheme.colors.text2,
                ),
        )
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = TetherTheme.colors.text,
            modifier =
                Modifier
                    .padding(
                        start = TetherSpace.space4,
                        end = TetherSpace.space4,
                        bottom = TetherSpace.space2,
                    ).semantics { heading() },
        )
    }
}
