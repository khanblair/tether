package app.tether.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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
import app.tether.design.tokens.TetherSpace

/**
 * A generic project picker used by screens that need a project without changing it. With
 * [showChat], a first row picks no project: a chat. That row shows even when there are no projects.
 */
@Composable
fun ProjectPickerSheet(
    projects: List<ProjectSummary>,
    selectedId: String?,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
    showChat: Boolean = false,
    onSelectChat: () -> Unit = {},
) {
    TetherSheet(
        title = stringResource(R.string.project_picker_title),
        onDismiss = onDismiss,
    ) {
        if (projects.isEmpty() && !showChat) {
            Column(
                modifier = Modifier.padding(TetherSpace.space4),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                Text(
                    text = stringResource(R.string.project_picker_no_projects),
                    style = MaterialTheme.typography.bodyMedium,
                    color = TetherTheme.colors.text2,
                )
            }
        } else {
            PickerRows(projects, selectedId, showChat, onSelect, onSelectChat)
        }
    }
}

@Composable
private fun PickerRows(
    projects: List<ProjectSummary>,
    selectedId: String?,
    showChat: Boolean,
    onSelect: (String) -> Unit,
    onSelectChat: () -> Unit,
) {
    val now = remember { System.currentTimeMillis() }
    LazyColumn {
        if (showChat) {
            item {
                PickerChatRow(selected = selectedId == null, onClick = onSelectChat)
            }
        }
        items(projects, key = ProjectSummary::id) { project ->
            val selected = project.id == selectedId
            ListRow(
                title = project.name,
                subtitle = projectLastActivity(project, now),
                leading = {
                    TetherIcon(
                        icon = TetherIcons.Folder,
                        contentDescription = null,
                        tint = TetherTheme.colors.text2,
                    )
                },
                trailing = { PickerSelectedMark(selected) },
                onClick = { onSelect(project.id) },
                modifier = Modifier.semantics { this.selected = selected },
            )
        }
    }
}

/** The first row of the picker: a chat, which has no project. */
@Composable
private fun PickerChatRow(
    selected: Boolean,
    onClick: () -> Unit,
) {
    ListRow(
        title = stringResource(R.string.project_picker_chat),
        subtitle = stringResource(R.string.project_picker_chat_hint),
        leading = {
            TetherIcon(
                icon = TetherIcons.FileText,
                contentDescription = null,
                tint = TetherTheme.colors.text2,
            )
        },
        trailing = { PickerSelectedMark(selected) },
        onClick = onClick,
        modifier = Modifier.semantics { this.selected = selected },
    )
}

@Composable
private fun PickerSelectedMark(selected: Boolean) {
    if (selected) {
        TetherIcon(
            icon = TetherIcons.CircleCheck,
            contentDescription = stringResource(R.string.project_picker_selected),
            tint = TetherTheme.colors.accent,
        )
    }
}

@Composable
private fun projectLastActivity(
    project: ProjectSummary,
    now: Long,
): String =
    stringResource(
        R.string.project_picker_last_active,
        relativeTime(now, project.lastActivityAt).text(),
    )
