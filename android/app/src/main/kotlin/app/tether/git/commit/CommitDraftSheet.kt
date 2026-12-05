package app.tether.git.commit

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.components.TetherSheet
import app.tether.git.GitGateway

/** The factory for [CommitDraftViewModel], for `viewModel(factory = ...)` at the call site. */
fun commitDraftViewModelFactory(
    projectId: String,
    gateway: GitGateway,
): ViewModelProvider.Factory =
    viewModelFactory {
        initializer { CommitDraftViewModel(projectId, gateway) }
    }

/**
 * The commit sheet. It collects [viewModel] and shows [CommitDraftContent] in a [TetherSheet].
 * [onCommit] gets the final message when the user taps Commit. Nothing is committed here.
 */
@Composable
fun CommitDraftSheet(
    viewModel: CommitDraftViewModel,
    onCommit: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    TetherSheet(title = stringResource(R.string.commit_draft_title), onDismiss = onDismiss) {
        CommitDraftContent(
            state = state,
            onMessageChange = viewModel::onMessageChange,
            onRetry = viewModel::retryDraft,
            onCommit = { onCommit(state.message) },
        )
    }
}
