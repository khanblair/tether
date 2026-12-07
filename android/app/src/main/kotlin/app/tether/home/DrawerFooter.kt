package app.tether.home

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import app.tether.R
import app.tether.design.SquarePen
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The drawer's bottom row, always in the same place: Settings on the left, a wide Search button
 * that opens message search, and New chat on the right. New chat is the primary action, so it is
 * the one round button in the accent. All three are as tall as a text field, and the Search button
 * has a field's fill, icon, and text, so the row reads as one control.
 */
@Composable
internal fun DrawerFooter(
    onOpenSettings: () -> Unit,
    onOpenSearch: () -> Unit,
    onNewSession: () -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FilledIconButton(
            onClick = onOpenSettings,
            modifier = Modifier.size(TetherSize.composerMin),
            colors =
                IconButtonDefaults.filledIconButtonColors(
                    containerColor = TetherTheme.colors.surfaceSunken,
                    contentColor = TetherTheme.colors.text2,
                ),
        ) {
            TetherIcon(
                icon = TetherIcons.Settings,
                contentDescription = stringResource(R.string.drawer_settings_action),
                tint = TetherTheme.colors.text2,
            )
        }
        SearchPill(onClick = onOpenSearch, modifier = Modifier.weight(1f))
        FilledIconButton(
            onClick = onNewSession,
            modifier = Modifier.size(TetherSize.composerMin),
            colors =
                IconButtonDefaults.filledIconButtonColors(
                    containerColor = TetherTheme.colors.accent,
                    contentColor = TetherTheme.colors.onAccent,
                ),
        ) {
            TetherIcon(
                icon = TetherIcons.SquarePen,
                contentDescription = stringResource(R.string.drawer_new_session_action),
                tint = TetherTheme.colors.onAccent,
            )
        }
    }
}

@Composable
private fun SearchPill(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .heightIn(min = TetherSize.composerMin)
                .clip(CircleShape)
                .background(TetherTheme.colors.surfaceSunken)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = TetherSpace.space5),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TetherIcon(
            icon = TetherIcons.Search,
            contentDescription = null,
            tint = TetherTheme.colors.text2,
        )
        Text(
            text = stringResource(R.string.drawer_search_pill),
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text3,
        )
    }
}
