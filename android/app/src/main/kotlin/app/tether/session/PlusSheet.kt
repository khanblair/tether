package app.tether.session

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherInputIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListRow
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSpace

/**
 * The plus sheet "Add to message": four rows for what the composer can take. [onPick] runs the
 * row's action. The caller closes the sheet. [rows] picks the rows to show; Home offers only
 * the ones that work before a session exists.
 */
@Composable
internal fun PlusSheet(
    draft: String,
    supportsImages: Boolean,
    onDismiss: () -> Unit,
    onPick: (PlusRow) -> Unit,
    modifier: Modifier = Modifier,
    webSearchSupported: Boolean = false,
    webSearch: Boolean = false,
    onWebSearchChange: ((Boolean) -> Unit)? = null,
    rows: List<PlusRow> = PlusRow.entries,
) {
    TetherSheet(
        title = stringResource(R.string.compose_plus_title),
        onDismiss = onDismiss,
        modifier = modifier,
    ) {
        rows.forEach { row ->
            PlusRowItem(row, plusIcon(row), draft, supportsImages, onPick)
        }
        if (webSearchSupported) {
            WebSearchToggle(webSearch, onWebSearchChange)
        }
    }
}

@Composable
private fun WebSearchToggle(
    checked: Boolean,
    onCheckedChange: ((Boolean) -> Unit)?,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.composer_web_search),
            modifier = Modifier.weight(1f),
        )
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

/** One row of the plus sheet. A row that is off shows the reason in place of its description. */
@Composable
private fun PlusRowItem(
    row: PlusRow,
    icon: ImageVector,
    draft: String,
    supportsImages: Boolean,
    onPick: (PlusRow) -> Unit,
) {
    val block = plusRowBlock(row, supportsImages, draft)
    val reason = block?.let { stringResource(it.labelRes) }
    val colors = TetherTheme.colors
    ListRow(
        title = stringResource(plusTitleRes(row)),
        subtitle = reason ?: stringResource(plusDescriptionRes(row)),
        leading = {
            TetherIcon(
                icon = icon,
                contentDescription = null,
                tint = if (block == null) colors.text2 else colors.textDisabled,
            )
        },
        enabled = block == null,
        onClick = if (block == null) ({ onPick(row) }) else null,
    )
}

private fun plusIcon(row: PlusRow): ImageVector =
    when (row) {
        PlusRow.PHOTO -> TetherInputIcons.Image
        PlusRow.CAMERA -> TetherInputIcons.Camera
        PlusRow.FILE -> TetherInputIcons.Paperclip
        PlusRow.MENTION -> TetherInputIcons.AtSign
        PlusRow.COMMANDS -> TetherInputIcons.SquareSlash
    }

@StringRes
private fun plusTitleRes(row: PlusRow): Int =
    when (row) {
        PlusRow.PHOTO -> R.string.compose_plus_photo
        PlusRow.CAMERA -> R.string.compose_plus_camera
        PlusRow.FILE -> R.string.compose_plus_file
        PlusRow.MENTION -> R.string.compose_plus_mention
        PlusRow.COMMANDS -> R.string.compose_plus_commands
    }

@StringRes
private fun plusDescriptionRes(row: PlusRow): Int =
    when (row) {
        PlusRow.PHOTO -> R.string.compose_plus_photo_sub
        PlusRow.CAMERA -> R.string.compose_plus_camera_sub
        PlusRow.FILE -> R.string.compose_plus_file_sub
        PlusRow.MENTION -> R.string.compose_plus_mention_sub
        PlusRow.COMMANDS -> R.string.compose_plus_commands_sub
    }
