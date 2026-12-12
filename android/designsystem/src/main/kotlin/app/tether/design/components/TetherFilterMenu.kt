package app.tether.design.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.design.ListFilter
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSpace

/**
 * One choice in a [FilterGroup]. [selected] puts the check at the end of the row. A choice that
 * would show nothing is [enabled] false and greyed.
 */
data class FilterOption(
    val label: String,
    val selected: Boolean,
    val enabled: Boolean = true,
    val onClick: () -> Unit,
)

/** A heading and the choices under it. A menu can hold several groups, like Show and Sort by. */
data class FilterGroup(
    val title: String?,
    val options: List<FilterOption>,
)

/**
 * The filter button for a list screen. It sits at the top right, shows an accent dot while any
 * filter or sort is not its default ([active]), and opens a [TetherPopoverMenu] with one section
 * per group. It replaces rows of filter chips: the choices stay one tap away and the list keeps
 * the room. A choice closes the menu. [contentDescription] names the button, for example "Filter
 * and sort".
 */
@Composable
fun TetherFilterMenu(
    contentDescription: String,
    active: Boolean,
    groups: List<FilterGroup>,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    Box(modifier = modifier) {
        AttentionIconButton(
            icon = TetherIcons.ListFilter,
            hasAttention = active,
            contentDescription = contentDescription,
            onClick = { expanded = true },
        )
        TetherPopoverMenu(expanded = expanded, onDismiss = { expanded = false }) {
            groups.forEachIndexed { index, group ->
                if (index > 0) TetherPopoverDivider()
                group.title?.let { FilterGroupTitle(it) }
                group.options.forEach { option ->
                    TetherPopoverItem(
                        label = option.label,
                        selected = option.selected,
                        enabled = option.enabled,
                        onClick = {
                            expanded = false
                            option.onClick()
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun FilterGroupTitle(title: String) {
    Text(
        text = title,
        style = MaterialTheme.typography.labelSmall,
        color = TetherTheme.colors.text3,
        modifier =
            Modifier
                .padding(horizontal = TetherSpace.space3, vertical = TetherSpace.space1)
                .semantics { heading() },
    )
}
