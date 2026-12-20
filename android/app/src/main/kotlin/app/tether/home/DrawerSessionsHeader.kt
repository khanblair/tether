package app.tether.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The Sessions header: the one way into the Sessions screen. It shows how many sessions need the
 * person, when any do, and a chevron that says it opens a screen.
 */
internal fun LazyListScope.sessionsHeader(
    attentionCount: Int,
    onOpen: () -> Unit,
) {
    item(key = "sessions-header") {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TetherSize.touchMin)
                    .clickable(role = Role.Button, onClick = onOpen)
                    .semantics(mergeDescendants = true) {}
                    .padding(end = TetherSpace.space4),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SectionTitle(
                text = stringResource(R.string.drawer_sessions_destination),
                modifier = Modifier.weight(1f),
            )
            if (attentionCount > 0) {
                Text(
                    text = attentionCount.toString(),
                    style = MaterialTheme.typography.labelMedium,
                    color = TetherTheme.colors.text2,
                )
                Spacer(Modifier.width(TetherSpace.space2))
            }
            TetherIcon(
                icon = TetherIcons.ChevronRight,
                contentDescription = null,
                tint = TetherTheme.colors.text3,
            )
        }
    }
}
