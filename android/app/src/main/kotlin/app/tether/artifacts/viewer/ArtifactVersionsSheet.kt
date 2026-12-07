package app.tether.artifacts.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.TextAuthor
import app.tether.artifacts.TextVersion
import app.tether.design.TetherTheme
import app.tether.design.components.ChipTone
import app.tether.design.components.ListRow
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.home.relativeTime
import app.tether.home.text
import app.tether.settings.SelectedMark

private const val SEPARATOR = " · "

private const val MILLIS_PER_SECOND = 1000L

/**
 * The sheet that lists the saved versions of an artifact, newest first. The version on screen has
 * a check mark, and the newest version has a Latest chip. Each row shows the author, how long ago
 * it was saved, and its note. Tapping a row calls [onPick] with its number. While [versions] is
 * null, a spinner shows in place of the list.
 */
@Composable
fun ArtifactVersionsSheet(
    versions: List<TextVersion>?,
    shownVersion: Long,
    latestVersion: Long,
    onPick: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifact_viewer_versions), onDismiss = onDismiss) {
        if (versions == null) {
            VersionsSpinner()
        } else {
            VersionList(
                versions = versions,
                shownVersion = shownVersion,
                latestVersion = latestVersion,
                onPick = onPick,
            )
        }
    }
}

/**
 * The versions sheet wired to the viewer. A pick calls [ViewerHandlers.onShowVersion] with its
 * number, then closes the sheet. Dismissing the sheet only calls [onClose].
 */
@Composable
internal fun ArtifactVersionsHost(
    state: ViewerState,
    handlers: ViewerHandlers,
    onClose: () -> Unit,
) {
    ArtifactVersionsSheet(
        versions = state.versions,
        shownVersion = state.artifact?.version ?: state.latestVersion,
        latestVersion = state.latestVersion,
        onPick = {
            handlers.onShowVersion(it)
            onClose()
        },
        onDismiss = onClose,
    )
}

/**
 * The pure text of a version row: the author, the time, and the note when it is not blank. The
 * [labels] map gives the text of each author. The note is trimmed.
 */
internal fun versionSubtitle(
    author: TextAuthor,
    note: String?,
    relative: String,
    labels: Map<TextAuthor, String>,
): String {
    val base = labels.getValue(author) + SEPARATOR + relative
    val trimmed = note?.trim().orEmpty()
    return if (trimmed.isEmpty()) base else base + SEPARATOR + trimmed
}

/** A neutral spinner in place of the list, while the versions load. */
@Composable
private fun VersionsSpinner() {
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

/** The versions, one row each. It scrolls when the list is taller than the sheet. */
@Composable
private fun VersionList(
    versions: List<TextVersion>,
    shownVersion: Long,
    latestVersion: Long,
    onPick: (Long) -> Unit,
) {
    val now = remember { System.currentTimeMillis() }
    val labels = TextAuthor.entries.associateWith { authorLabel(it) }
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        versions.forEach { version ->
            ListRow(
                title = stringResource(R.string.artifact_viewer_version, version.number),
                subtitle =
                    versionSubtitle(
                        author = version.author,
                        note = version.note,
                        relative =
                            relativeTime(
                                now,
                                version.savedAtSeconds * MILLIS_PER_SECOND,
                            ).text(),
                        labels = labels,
                    ),
                trailing = {
                    VersionMarks(
                        latest = version.number == latestVersion,
                        shown = version.number == shownVersion,
                    )
                },
                onClick = { onPick(version.number) },
            )
        }
    }
}

/** The Latest chip on the newest version, and the check mark on the version on screen. */
@Composable
private fun VersionMarks(
    latest: Boolean,
    shown: Boolean,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        if (latest) {
            TetherChip(
                label = stringResource(R.string.artifact_viewer_latest),
                tone = ChipTone.Neutral,
            )
        }
        if (shown) {
            SelectedMark()
        }
    }
}

/** The label of an author, as the sheet shows it. */
@Composable
private fun authorLabel(author: TextAuthor): String =
    stringResource(
        when (author) {
            TextAuthor.Agent -> R.string.artifact_viewer_author_agent
            TextAuthor.You -> R.string.artifact_viewer_author_you
            TextAuthor.Restore -> R.string.artifact_viewer_author_restored
        },
    )
