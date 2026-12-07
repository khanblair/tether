package app.tether.session.tools

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tether.R
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactToolResult
import app.tether.artifacts.LocalArtifactOpener
import app.tether.artifacts.isArtifactWriteTool
import app.tether.artifacts.parseArtifactToolResult
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus

/**
 * The transcript card of a finished `artifact_create` or `artifact_update` call: a format icon,
 * the title, and "Made" or "Updated" with the format and version. The whole card is one tap
 * target that opens the artifact in the viewer through [LocalArtifactOpener]. [updated] is true
 * for an update call.
 */
@Composable
fun ArtifactCard(
    result: ArtifactToolResult,
    updated: Boolean,
    modifier: Modifier = Modifier,
) {
    val opener = LocalArtifactOpener.current
    val title = result.title.ifBlank { stringResource(R.string.artifact_card_untitled) }
    val openLabel = stringResource(R.string.artifact_card_open, title)
    ToolCardSurface(modifier = modifier) {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TetherSize.touchMin)
                    .clickable(role = Role.Button, onClickLabel = openLabel) {
                        opener(result.id)
                    }.semantics { contentDescription = openLabel }
                    .padding(horizontal = TetherSpace.space3, vertical = TetherSpace.space2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ArtifactCardBody(
                icon = artifactCardIcon(result.format),
                title = title,
                meta = artifactCardMeta(result, updated),
            )
        }
    }
}

/** The icon, title, and meta line of an artifact card, with the open chevron at the end. */
@Composable
private fun RowScope.ArtifactCardBody(
    icon: ImageVector,
    title: String,
    meta: String,
) {
    val colors = TetherTheme.colors
    TetherIcon(
        icon = icon,
        contentDescription = null,
        tint = colors.text2,
        size = TetherSize.iconS,
    )
    Spacer(Modifier.width(TetherSpace.space2))
    Column(modifier = Modifier.weight(1f)) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelLarge,
            color = colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = meta,
            style = MaterialTheme.typography.labelSmall,
            color = colors.text2,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
    Spacer(Modifier.width(TetherSpace.space2))
    TetherIcon(
        icon = TetherIcons.ChevronRight,
        contentDescription = null,
        tint = colors.text2,
        size = TetherSize.iconS,
    )
}

/**
 * The artifact result of a call that should show as an artifact card: a successful create or
 * update whose output parses. Any other call returns null and keeps its normal card.
 */
internal fun artifactCardResult(call: ToolCallUi): ArtifactToolResult? {
    if (!isArtifactWriteTool(call.tool) || call.status != ToolStatus.Succeeded) return null
    return parseArtifactToolResult(call.output)
}

/** The meta line: "Made · Web page · Version 1", or without the format when it is unknown. */
@Composable
private fun artifactCardMeta(
    result: ArtifactToolResult,
    updated: Boolean,
): String {
    val verbRes = if (updated) R.string.artifact_card_updated else R.string.artifact_card_made
    val verb = stringResource(verbRes)
    val format = result.format
    return if (format == null) {
        stringResource(R.string.artifact_card_meta_no_format, verb, result.version)
    } else {
        stringResource(
            R.string.artifact_card_meta,
            verb,
            stringResource(artifactCardFormatRes(format)),
            result.version,
        )
    }
}

private fun artifactCardFormatRes(format: ArtifactFormat): Int =
    when (format) {
        ArtifactFormat.Document -> R.string.artifact_viewer_format_document
        ArtifactFormat.WebPage -> R.string.artifact_viewer_format_web_page
        ArtifactFormat.Image -> R.string.artifact_viewer_format_image
        ArtifactFormat.Code -> R.string.artifact_viewer_format_code
        ArtifactFormat.Table -> R.string.artifact_viewer_format_table
    }

private fun artifactCardIcon(format: ArtifactFormat?): ImageVector =
    when (format) {
        ArtifactFormat.WebPage -> TetherIcons.Globe
        ArtifactFormat.Code -> TetherIcons.Terminal
        ArtifactFormat.Document, ArtifactFormat.Image, ArtifactFormat.Table, null ->
            TetherIcons.FileText
    }
