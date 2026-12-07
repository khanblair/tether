package app.tether.search

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tether.R
import app.tether.design.Clock
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The recent searches, shown when the field is empty: a heading with "Clear all", then one row per
 * search. A tap on a row searches those words. The X on a row removes that one search.
 */
fun LazyListScope.recentSearchItems(
    recents: List<String>,
    onUse: (String) -> Unit,
    onRemove: (String) -> Unit,
    onClear: () -> Unit,
) {
    item(key = "recent-head") { RecentHeader(onClear) }
    items(recents, key = { "recent:$it" }) { query ->
        RecentRow(query = query, onUse = onUse, onRemove = onRemove)
    }
}

@Composable
private fun RecentHeader(onClear: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.search_recent_title),
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text3,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        TetherTextButton(
            label = stringResource(R.string.search_recent_clear_all),
            onClick = onClear,
        )
    }
}

@Composable
private fun RecentRow(
    query: String,
    onUse: (String) -> Unit,
    onRemove: (String) -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .clickable(role = Role.Button, onClick = { onUse(query) })
                .padding(start = TetherSpace.space4, end = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TetherIcon(icon = TetherIcons.Clock, contentDescription = null)
        Spacer(Modifier.width(TetherSpace.space3))
        Text(
            text = query,
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        TetherIconButton(
            icon = TetherIcons.X,
            contentDescription = stringResource(R.string.search_recent_remove, query),
            onClick = { onRemove(query) },
        )
    }
}
