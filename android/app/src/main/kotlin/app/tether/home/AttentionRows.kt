package app.tether.home

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListRow
import app.tether.design.components.SessionState
import app.tether.design.components.StatusMark
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.session.sessionTitleText

// The rows that say what needs the user. Home's Needs you card and the Sessions screen use them,
// so both lists word and act the same. The old Needs attention screen is now the Sessions screen.

@Composable
internal fun ApprovalRow(
    row: AttentionItem.Approval,
    onClick: () -> Unit,
) {
    ListRow(
        title = sessionTitleText(row.title),
        subtitle = stringResource(R.string.attention_approval_sub, row.projectName),
        leading = { StatusMark(state = SessionState.Waiting) },
        trailing = { Chevron() },
        onClick = onClick,
        titleMaxLines = 1,
    )
}

@Composable
internal fun FailureRow(
    row: AttentionItem.Failure,
    now: Long,
    onClick: () -> Unit,
    onDismiss: () -> Unit,
) {
    val ago = relativeTime(now, row.updatedAt).text()
    ListRow(
        title = sessionTitleText(row.title),
        subtitle = stringResource(R.string.attention_failed_sub, row.projectName, ago),
        leading = { StatusMark(state = SessionState.Failed) },
        trailing = {
            TetherIconButton(
                icon = TetherIcons.X,
                contentDescription = stringResource(R.string.attention_failed_dismiss),
                onClick = onDismiss,
            )
        },
        onClick = onClick,
        titleMaxLines = 1,
    )
}

@Composable
internal fun UpdateRow(
    row: AttentionItem.Update,
    onClick: () -> Unit,
) {
    ListRow(
        title = stringResource(R.string.updates_available_title, row.newVersion),
        subtitle = stringResource(R.string.attention_update_sub, row.currentVersion),
        leading = {
            TetherIcon(
                icon = TetherIcons.CircleDot,
                contentDescription = null,
                tint = TetherTheme.colors.text2,
            )
        },
        trailing = { Chevron() },
        onClick = onClick,
    )
}

/** One Needs attention row for any item. Home uses it, so both lists word and act the same. */
@Composable
internal fun AttentionItemRow(
    item: AttentionItem,
    now: Long,
    onOpenSession: (String) -> Unit,
    onOpenAbout: () -> Unit,
    onDismissFailure: (AttentionItem.Failure) -> Unit,
) {
    when (item) {
        is AttentionItem.Approval ->
            ApprovalRow(
                row = item,
                onClick = { onOpenSession(item.sessionId) },
            )
        is AttentionItem.Failure ->
            FailureRow(
                row = item,
                now = now,
                onClick = { onOpenSession(item.sessionId) },
                onDismiss = { onDismissFailure(item) },
            )
        is AttentionItem.Update -> UpdateRow(row = item, onClick = onOpenAbout)
    }
}

@Composable
private fun Chevron() {
    TetherIcon(
        icon = TetherIcons.ChevronRight,
        contentDescription = null,
        tint = TetherTheme.colors.text3,
    )
}
