package app.tether.artifacts

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListRow
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSheet

/**
 * Picks the format of the next artifact. Each row names a format and what it makes. The caller
 * closes the sheet in [onSelect].
 */
@Composable
fun ArtifactFormatSheet(
    selected: ArtifactFormat,
    onSelect: (ArtifactFormat) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(
        title = stringResource(R.string.artifact_agent_format_sheet_title),
        onDismiss = onDismiss,
    ) {
        ArtifactFormat.entries.forEach { format ->
            val isSelected = format == selected
            ListRow(
                title = stringResource(format.labelRes()),
                subtitle = stringResource(format.descriptionRes()),
                leading = {
                    TetherIcon(
                        icon = format.icon(),
                        contentDescription = null,
                        tint = TetherTheme.colors.text2,
                    )
                },
                trailing = { FormatSelectedMark(isSelected) },
                onClick = { onSelect(format) },
                modifier = Modifier.semantics { this.selected = isSelected },
            )
        }
    }
}

@Composable
private fun FormatSelectedMark(selected: Boolean) {
    if (selected) {
        TetherIcon(
            icon = TetherIcons.CircleCheck,
            contentDescription = stringResource(R.string.project_picker_selected),
            tint = TetherTheme.colors.accent,
        )
    }
}
