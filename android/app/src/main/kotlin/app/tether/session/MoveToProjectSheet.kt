package app.tether.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListRow
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.home.ProjectSummary
import app.tether.home.relativeTime
import app.tether.home.text

/**
 * The sheet that moves a chat into a project. It shows a hint and the projects, most recently
 * active first. While the move runs, a progress indicator replaces the list, and taps do nothing.
 * A refused move keeps the sheet open and shows why in a banner.
 */
@Composable
fun MoveToProjectSheet(
    state: MoveToProjectState,
    onMove: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.session_move_title), onDismiss = onDismiss) {
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.session_move_hint),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
            state.failure?.let { failure ->
                InlineBanner(
                    text = stringResource(moveFailureTextRes(failure)),
                    tone = BannerTone.Danger,
                )
            }
            val projects = state.projects
            if (state.moving || projects == null) {
                MovingIndicator()
            } else if (projects.isEmpty()) {
                Text(
                    text = stringResource(R.string.project_picker_no_projects),
                    style = MaterialTheme.typography.bodyMedium,
                    color = TetherTheme.colors.text2,
                )
            } else {
                MoveProjectList(projects = projects, onMove = onMove)
            }
        }
    }
}

/** The list of projects to pick from. It scrolls when the list is taller than the sheet. */
@Composable
private fun MoveProjectList(
    projects: List<ProjectSummary>,
    onMove: (String) -> Unit,
) {
    val now = remember { System.currentTimeMillis() }
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        projects.forEach { project ->
            ListRow(
                title = project.name,
                subtitle =
                    stringResource(
                        R.string.project_picker_last_active,
                        relativeTime(now, project.lastActivityAt).text(),
                    ),
                leading = {
                    TetherIcon(
                        icon = TetherIcons.Folder,
                        contentDescription = null,
                        tint = TetherTheme.colors.text2,
                    )
                },
                onClick = { onMove(project.id) },
            )
        }
    }
}

/** A neutral spinner in place of the list, while the projects load or the move runs. */
@Composable
private fun MovingIndicator() {
    Box(
        modifier = Modifier.fillMaxWidth().padding(vertical = TetherSpace.space4),
        contentAlignment = Alignment.Center,
    ) {
        CircularProgressIndicator(
            modifier = Modifier.size(TetherSize.iconS),
            color = TetherTheme.colors.text2,
        )
    }
}

/**
 * The move sheet for a chat. The core copies the chat's files into the picked project and makes
 * it a project session. Then the sheet closes with a message, the lists reload, and the screen
 * reloads.
 */
@Composable
internal fun MoveToProjectHost(
    open: OpenSheet,
    deps: SessionSheetDeps,
    env: SessionSheetEnv,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val viewModel: MoveToProjectViewModel =
        viewModel(
            key = "move-${open.token}",
            factory =
                MoveToProjectViewModel.factory(deps, env.projects) { projectName ->
                    env.messages.show(context.getString(R.string.session_move_done, projectName))
                    env.sessionsChanged()
                    onDismiss()
                    env.reopenSession()
                },
        )
    val state by viewModel.state.collectAsStateWithLifecycle()
    MoveToProjectSheet(state = state, onMove = viewModel::move, onDismiss = onDismiss)
}
