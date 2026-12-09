package app.tether.design.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The last row of a list that shows only its first rows. The caller words [label] as "Show 5
 * more" while collapsed and "Show less" while [expanded]. The chevron points the way the list
 * will move. The row is quiet on purpose: accent is kept for "your move".
 */
@Composable
fun ShowMoreRow(
    label: String,
    expanded: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = TetherSpace.space4),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = TetherTheme.colors.text2,
        )
        TetherIcon(
            icon = if (expanded) TetherIcons.ChevronUp else TetherIcons.ChevronDown,
            contentDescription = null,
            tint = TetherTheme.colors.text3,
            size = TetherSize.iconXs,
        )
    }
}

/**
 * The rows to draw for a list that shows its first [limit] rows until [expanded]. A list that
 * fits in [limit] always shows every row.
 */
fun <T> List<T>.limitedTo(
    limit: Int,
    expanded: Boolean,
): List<T> = if (expanded || size <= limit) this else take(limit)

/** How many rows a list hides while collapsed to [limit]. Zero means no toggle is needed. */
fun List<*>.hiddenBeyond(limit: Int): Int = (size - limit).coerceAtLeast(0)
