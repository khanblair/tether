package app.tether.git

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.PrimaryButton
import app.tether.design.tokens.TetherSpace

/**
 * The Changes list with the Commit button pinned under it. The button shows only while there is a
 * change to commit and [onCommit] is set. With staged changes it commits those; with none staged
 * the core stages every change first, and the label says so.
 */
@Composable
internal fun ChangesWithCommit(
    content: ChangesContent,
    onOpenDiff: (path: String, staged: Boolean) -> Unit,
    onCommit: (() -> Unit)?,
) {
    val hasChanges = content.staged.isNotEmpty() || content.unstaged.isNotEmpty()
    Column(modifier = Modifier.fillMaxSize()) {
        Box(modifier = Modifier.weight(1f)) { ChangesList(content, onOpenDiff) }
        if (onCommit != null && hasChanges) {
            val label =
                if (content.staged.isNotEmpty()) {
                    R.string.git_commit_staged
                } else {
                    R.string.git_commit_all
                }
            PrimaryButton(
                label = stringResource(label),
                onClick = onCommit,
                modifier = Modifier.fillMaxWidth().padding(vertical = TetherSpace.space3),
            )
        }
    }
}
