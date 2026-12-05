package app.tether.settings.quality

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage

/**
 * The quality gate settings: the built-in smell and slop rules of the open project, with their
 * effective limits. A limit is edited in a sheet and takes effect on the next quality check.
 *
 * [onNewProject] is offered when no project is open.
 */
@Composable
fun QualitySettingsScreen(
    viewModel: QualityViewModel,
    onBack: () -> Unit,
    onNewProject: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    SettingsPage(title = stringResource(R.string.quality_title), onBack = onBack) {
        when (val screen = state.screen) {
            QualityScreenState.Loading -> QualitySkeleton()
            QualityScreenState.NoProject -> QualityNoProject(onNewProject = onNewProject)
            is QualityScreenState.Failed ->
                InlineBanner(
                    text = stringResource(screen.failure.messageRes()),
                    tone = BannerTone.Danger,
                    actionLabel = stringResource(R.string.quality_retry),
                    onAction = viewModel::retry,
                )
            is QualityScreenState.Content ->
                QualityContentList(content = screen.content, onOpen = viewModel::openEditor)
        }
    }
    state.editor?.let { editor ->
        QualityEditSheet(
            editor = editor,
            onTextChange = viewModel::editText,
            onSave = viewModel::save,
            onReset = viewModel::resetToDefault,
            onDismiss = viewModel::dismissEditor,
        )
    }
}

/** The empty state for no open project: the reason, and the one action that fixes it. */
@Composable
private fun QualityNoProject(onNewProject: () -> Unit) {
    Column(modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4)) {
        Text(
            text = stringResource(R.string.quality_no_project_title),
            style = MaterialTheme.typography.titleMedium,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.quality_no_project_body),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(top = TetherSpace.space2),
        )
        PrimaryButton(
            label = stringResource(R.string.quality_new_project),
            onClick = onNewProject,
            modifier = Modifier.padding(top = TetherSpace.space4),
        )
    }
}
