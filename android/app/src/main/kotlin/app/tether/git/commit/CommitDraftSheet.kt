package app.tether.git.commit

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
 * Commit runs through [viewModel]. [onCommitted] gets the new commit id once, when it worked;
 * the caller closes the sheet then. A failed commit keeps the sheet open with the reason.
 */
@Composable
fun CommitDraftSheet(
    viewModel: CommitDraftViewModel,
    onCommitted: (commitId: String) -> Unit,
    onDismiss: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.committedId) {
        state.committedId?.let(onCommitted)
    }
    TetherSheet(title = stringResource(R.string.commit_draft_title), onDismiss = onDismiss) {
        CommitDraftContent(
            state = state,
            onMessageChange = viewModel::onMessageChange,
            onRetry = viewModel::retryDraft,
            onCommit = viewModel::commit,
        )
    }
}
