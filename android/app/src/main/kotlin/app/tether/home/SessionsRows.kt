package app.tether.home

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.Archive
import app.tether.design.Check
import app.tether.design.EllipsisVertical
import app.tether.design.Pencil
import app.tether.design.Pin
import app.tether.design.PinOff
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListRow
import app.tether.design.components.StatusMark
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherPopoverItem
import app.tether.design.components.TetherPopoverMenu
import app.tether.session.sessionTitleText

/** What the Sessions screen reports to its host. */
internal class SessionsHandlers(
    val onOpenMenu: () -> Unit,
    val onOpenSession: (String) -> Unit,
    val onOpenAbout: () -> Unit,
    val onNewSession: () -> Unit,
    val onRename: (SessionSummary) -> Unit,
)

/** What one row of the Sessions list can do. */
internal class SessionRowActions(
    val onOpen: () -> Unit,
    val onToggleSelected: () -> Unit,
    val onPin: () -> Unit,
    val onArchive: () -> Unit,
    val onRename: () -> Unit,
)

/**
 * One row of the Sessions list. In selection mode the row shows a checkbox and a tap toggles it.
 * Otherwise a tap opens the session, a long press starts selection, and the overflow button holds
 * the same actions in a popover, so nothing depends on the long press.
 */
@Composable
internal fun SessionListRow(
    session: SessionSummary,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    archived: Boolean,
    actions: SessionRowActions,
) {
    val title = sessionTitleText(session.title)
    if (selecting) {
        ListRow(
            title = title,
            subtitle = sessionSubtitle(session, now),
            modifier = Modifier.semantics { this.selected = selected },
            leading = {
                Checkbox(
                    checked = selected,
                    onCheckedChange = null,
                    colors =
                        CheckboxDefaults.colors(
                            checkedColor = TetherTheme.colors.accent,
                            checkmarkColor = TetherTheme.colors.onAccent,
                            uncheckedColor = TetherTheme.colors.lineInput,
                        ),
                )
            },
            onClick = actions.onToggleSelected,
            titleMaxLines = 1,
            subtitleMaxLines = 1,
        )
        return
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ListRow(
            title = title,
            subtitle = sessionSubtitle(session, now),
            modifier = Modifier.weight(1f),
            leading = { StatusMark(state = session.state) },
            onClick = actions.onOpen,
            onLongClick = actions.onToggleSelected,
            titleMaxLines = 1,
            subtitleMaxLines = 1,
        )
        SessionRowMenu(
            title = title,
            pinned = session.pinned,
            archived = archived,
            actions = actions,
        )
    }
}

@Composable
private fun SessionRowMenu(
    title: String,
    pinned: Boolean,
    archived: Boolean,
    actions: SessionRowActions,
) {
    var open by remember { mutableStateOf(false) }
    // The menu opens at its parent, so the button and the menu share one box.
    Box {
        TetherIconButton(
            icon = TetherIcons.EllipsisVertical,
            contentDescription = stringResource(R.string.sessions_row_actions, title),
            onClick = { open = true },
        )
        SessionRowPopover(
            expanded = open,
            onDismiss = { open = false },
            pinned = pinned,
            archived = archived,
            actions = actions,
        )
    }
}

@Composable
private fun SessionRowPopover(
    expanded: Boolean,
    onDismiss: () -> Unit,
    pinned: Boolean,
    archived: Boolean,
    actions: SessionRowActions,
) {
    TetherPopoverMenu(expanded = expanded, onDismiss = onDismiss) {
        TetherPopoverItem(
            label = stringResource(R.string.sessions_select),
            icon = TetherIcons.Check,
            onClick = {
                onDismiss()
                actions.onToggleSelected()
            },
        )
        if (!archived) {
            TetherPopoverItem(
                label =
                    stringResource(
                        if (pinned) R.string.sessions_unpin else R.string.sessions_pin,
                    ),
                icon = if (pinned) TetherIcons.PinOff else TetherIcons.Pin,
                onClick = {
                    onDismiss()
                    actions.onPin()
                },
            )
            TetherPopoverItem(
                label = stringResource(R.string.sessions_rename),
                icon = TetherIcons.Pencil,
                onClick = {
                    onDismiss()
                    actions.onRename()
                },
            )
        }
        TetherPopoverItem(
            label =
                stringResource(
                    if (archived) R.string.sessions_unarchive else R.string.sessions_archive,
                ),
            icon = TetherIcons.Archive,
            onClick = {
                onDismiss()
                actions.onArchive()
            },
        )
    }
}
