package app.tether.appearance

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.SectionTitle
import app.tether.design.components.SegmentedControl

/** The Tool details choice of the Appearance screen: Compact or Full, with a line that says so. */
@Composable
internal fun ToolDetailsSection(
    selected: ToolDetails,
    onSelect: (ToolDetails) -> Unit,
) {
    val labels =
        mapOf(
            ToolDetails.Compact to stringResource(R.string.appearance_tool_details_compact),
            ToolDetails.Full to stringResource(R.string.appearance_tool_details_full),
        )
    SectionTitle(text = stringResource(R.string.appearance_tool_details))
    SegmentedControl(
        options = ToolDetails.entries,
        selected = selected,
        onSelect = onSelect,
        label = { labels.getValue(it) },
    )
    Text(
        text = stringResource(R.string.appearance_tool_details_hint),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text3,
    )
}
