package app.tether.storage.projects

import android.text.format.Formatter
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BadgeTone
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.StatusBadge
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage
import app.tether.storage.ProjectStorage
import app.tether.storage.archive.ArchiveSheetDeps

/**
 * Settings > Storage > Projects: each project's size, largest first, a sheet to delete one, and
 * the Archive to file and Restore from file flows.
 */
@Composable
fun ProjectsStorageScreen(
    viewModel: ProjectsStorageViewModel,
    archive: ArchiveSheetDeps,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    SettingsPage(title = stringResource(R.string.storage_projects_title), onBack = onBack) {
        ProjectsContent(state = state, onOpen = viewModel::open)
    }
    ProjectSheet(
        state = state,
        onChoose = viewModel::choose,
        onConfirm = viewModel::confirmDelete,
        onDismiss = viewModel::dismiss,
        archive = archive,
        onFlowFinished = { message ->
            viewModel.finishFlow()
            message?.let(archive.showMessage)
        },
    )
}

/** The intro line, then the rows, an empty line, or the load failure. */
@Composable
private fun ProjectsContent(
    state: ProjectsStorageState,
    onOpen: (ProjectStorage) -> Unit,
) {
    Text(
        text = stringResource(R.string.storage_projects_intro),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
        modifier = Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
    )
    val projects = state.projects
    when {
        projects != null && projects.isNotEmpty() ->
            ListGroup {
                projects.forEach { project ->
                    ProjectRow(project = project, onClick = { onOpen(project) })
                }
            }
        projects != null ->
            Text(
                text = stringResource(R.string.storage_projects_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
        state.loadFailed ->
            InlineBanner(
                text = stringResource(R.string.storage_projects_load_failed),
                tone = BannerTone.Danger,
            )
        else -> Unit
    }
}

/** One project: its name, its files and history sizes, and its total with the folder badge. */
@Composable
private fun ProjectRow(
    project: ProjectStorage,
    onClick: () -> Unit,
) {
    ListRow(
        title = project.name,
        subtitle = projectDetail(project),
        trailing = { ProjectTrailing(project) },
        onClick = onClick,
    )
}

/**
 * The files, history, and session line for [project]. Shared with the sheets. An archived project
 * shows where its files were saved instead of the file size.
 */
@Composable
internal fun projectDetail(project: ProjectStorage): String {
    val context = LocalContext.current
    if (project.isArchived) {
        return stringResource(
            R.string.archive_file_saved_detail,
            project.archivedName.orEmpty(),
            Formatter.formatShortFileSize(context, project.archivedBytes),
            Formatter.formatShortFileSize(context, project.historyBytes),
        )
    }
    val sessions = sessionCountInt(project.sessionCount)
    return pluralStringResource(
        R.plurals.storage_projects_detail,
        sessions,
        Formatter.formatShortFileSize(context, project.filesBytes),
        Formatter.formatShortFileSize(context, project.historyBytes),
        sessions,
    )
}

@Composable
private fun ProjectTrailing(project: ProjectStorage) {
    val context = LocalContext.current
    Column(horizontalAlignment = Alignment.End) {
        Text(
            text = Formatter.formatShortFileSize(context, project.totalBytes),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        if (project.isArchived) {
            StatusBadge(
                label = stringResource(R.string.archive_file_badge),
                tone = BadgeTone.Neutral,
            )
        }
        if (!project.inPrivateStorage) {
            StatusBadge(
                label = stringResource(R.string.storage_projects_folder_badge),
                tone = BadgeTone.Neutral,
            )
        }
    }
}
