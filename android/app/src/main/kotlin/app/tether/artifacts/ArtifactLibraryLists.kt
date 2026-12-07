package app.tether.artifacts

import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace

private const val MILLIS_PER_SECOND = 1000L

@Composable
internal fun ArtifactList(
    items: List<ArtifactSummary>,
    onOpen: (ArtifactSummary) -> Unit,
    onActions: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    androidx.compose.foundation.lazy.LazyColumn(
        modifier = modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        items(items.size, key = { items[it].id }) { index ->
            val item = items[index]
            ListGroup {
                ListRow(
                    title = item.title,
                    subtitle = rowSubtitle(item),
                    leading = { ArtifactRowIcon(item) },
                    trailing = {
                        TetherIconButton(
                            icon = TetherIcons.ChevronDown,
                            contentDescription =
                                stringResource(
                                    R.string.artifacts_more,
                                    item.title,
                                ),
                            onClick = { onActions(item.id) },
                        )
                    },
                    onClick = { onOpen(item) },
                )
            }
        }
    }
}

/** The format of an agent-made artifact, or when an editor artifact was last edited. */
@Composable
private fun rowSubtitle(item: ArtifactSummary): String {
    val format = item.format
    return if (format != null) {
        stringResource(format.labelRes())
    } else {
        stringResource(
            R.string.artifacts_updated,
            DateUtils.getRelativeTimeSpanString(item.updatedAtSeconds * MILLIS_PER_SECOND),
        )
    }
}

/** The format icon for an agent-made artifact, or the editor kind icon for the rest. */
@Composable
private fun ArtifactRowIcon(item: ArtifactSummary) {
    val format = item.format
    if (format != null) {
        TetherIcon(icon = format.icon(), contentDescription = null, tint = TetherTheme.colors.text2)
    } else {
        ArtifactKindIcon(item.kind)
    }
}

@Composable
internal fun TemplateList(
    items: List<ArtifactTemplate>,
    onPreview: (ArtifactTemplate) -> Unit,
    modifier: Modifier = Modifier,
) {
    androidx.compose.foundation.lazy.LazyColumn(
        modifier = modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        items(items.size, key = { items[it].id }) { index ->
            val template = items[index]
            ListGroup {
                ListRow(
                    title = template.title,
                    subtitle = template.description,
                    leading = { ArtifactKindIcon(template.kind) },
                    onClick = { onPreview(template) },
                )
            }
        }
    }
}

@Composable
internal fun LoadFailed(onRetry: () -> Unit) {
    Column(modifier = Modifier.padding(TetherSpace.space4)) {
        InlineBanner(
            text = stringResource(R.string.artifacts_load_failed),
            tone = BannerTone.Danger,
        )
        TetherTextButton(label = stringResource(R.string.artifacts_try_again), onClick = onRetry)
    }
}

@Composable
internal fun EmptyLibrary(searching: Boolean) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        Text(
            text =
                stringResource(
                    if (searching) {
                        R.string.artifacts_empty_search
                    } else {
                        R.string.artifact_agent_empty_title
                    },
                ),
            style = MaterialTheme.typography.titleMedium,
            color = TetherTheme.colors.text,
        )
        if (!searching) {
            Text(
                text = stringResource(R.string.artifact_agent_empty_body),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
        }
    }
}
