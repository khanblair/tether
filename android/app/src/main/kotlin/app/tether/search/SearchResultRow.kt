package app.tether.search

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** The share of the row width the label may take at most. The title gets the rest. */
private const val LABEL_SHARE = 0.4f

/**
 * One result: the group icon, the title and one snippet line with the matched words in bold, and
 * the label at the end. The row merges its text for TalkBack, so it reads title, snippet, label.
 */
@Composable
fun SearchResultRow(
    result: SearchResult,
    query: String,
    onClick: () -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .clickable(role = Role.Button, onClick = onClick)
                .semantics(mergeDescendants = true) {}
                .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TetherIcon(
            icon = groupIcon(result.group),
            contentDescription = null,
            tint = TetherTheme.colors.text2,
        )
        Spacer(Modifier.width(TetherSpace.space3))
        ResultText(result = result, query = query)
        result.label?.let { label ->
            Spacer(Modifier.width(TetherSpace.space3))
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = TetherTheme.colors.text2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(LABEL_SHARE, fill = false),
            )
        }
    }
}

/** The title, then one snippet line with the matched words in bold. */
@Composable
private fun RowScope.ResultText(
    result: SearchResult,
    query: String,
) {
    Column(modifier = Modifier.weight(1f)) {
        Text(
            text = highlightMatches(result.title, query),
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        result.snippet?.let { snippet ->
            Text(
                text = highlightMatches(snippet, query),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
