package app.tether.session

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.session.notices.ContextMeter
import app.tether.session.notices.CostMeter

/**
 * The status line parts in the order they show. The context percentage and the cost show only when
 * they are known.
 */
internal fun statusLineParts(
    hasContext: Boolean,
    hasCost: Boolean,
): List<StatusPart> =
    listOfNotNull(
        StatusPart.Model,
        StatusPart.Mode,
        StatusPart.Context.takeIf { hasContext },
        StatusPart.Cost.takeIf { hasCost },
    )

/**
 * Always visible between the transcript and composer: model · mode · context · cost. The model
 * shows [modelName] when it is known, without the vendor prefix that some catalogs add, such as
 * "Google: ". The model and mode segments open their sheets, and the cost opens [onOpenCost] when
 * it is set. Every mode, Bypass too, shows in the same plain style. Every part sits in a
 * [StatusCell], so the gaps between the parts are the same.
 */
@Composable
fun StatusLine(
    status: SessionStatus?,
    usage: SessionUsage?,
    modelName: String?,
    onModelClick: (() -> Unit)?,
    onModeClick: (() -> Unit)?,
    onOpenCost: (() -> Unit)? = null,
) {
    val percent = status?.contextPercent
    val parts = statusLineParts(hasContext = status != null, hasCost = usage != null)
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.statusLine)
                // Each cell pads its own sides, so the first label lines up with the screen margin.
                .padding(horizontal = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        parts.forEachIndexed { index, part ->
            if (index > 0) StatusText(SEPARATOR)
            when (part) {
                StatusPart.Model ->
                    StatusSegment(
                        shortModelName(
                            modelName ?: status?.modelId ?: stringResource(R.string.status_unknown),
                        ),
                        onModelClick,
                        R.string.session_change_model,
                        // Weighted, so the other parts keep their width and the name is cut.
                        modifier = Modifier.weight(1f, fill = false),
                    )
                StatusPart.Mode ->
                    StatusSegment(
                        modeLabel(status?.mode),
                        onModeClick,
                        R.string.session_change_mode,
                    )
                StatusPart.Context ->
                    status?.let {
                        ContextMeter(
                            percent = percent,
                            contextTokens = it.contextTokens,
                        )
                    }
                StatusPart.Cost ->
                    usage?.let {
                        CostMeter(
                            costMicros = it.costMicros,
                            onClick = onOpenCost,
                        )
                    }
            }
        }
    }
}

private const val BYPASS_MODE = "bypass"

// A middle dot with no spaces around it. The cells' own side padding makes the gap.
private const val SEPARATOR = "\u00B7"

/**
 * The model name for the status line. Some catalogs write the vendor in front, such as
 * "DeepSeek: DeepSeek V4.1 Flash". The line is short and the vendor is in the model sheet, so the
 * prefix is cut. A name with nothing after the colon keeps its text.
 */
internal fun shortModelName(name: String): String {
    val cut = name.indexOf(": ")
    if (cut < 0) return name
    return name.substring(cut + 2).trim().ifEmpty { name }
}

/**
 * One cell of the status line. Every cell has the same side padding, so the gaps between the
 * parts are even whatever the text. A cell with an [onClick] is a button with a 48 dp tall touch
 * target, and the padding is part of it. The text keeps its size.
 */
@Composable
internal fun StatusCell(
    onClick: (() -> Unit)?,
    onClickLabel: String?,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val tap =
        if (onClick == null) {
            Modifier
        } else {
            Modifier
                .heightIn(min = TetherSize.touchMin)
                .clickable(role = Role.Button, onClickLabel = onClickLabel, onClick = onClick)
        }
    Box(
        modifier = modifier.then(tap).padding(horizontal = TetherSpace.space2),
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

/** A part of the line that opens a sheet when [onClick] is set. */
@Composable
private fun StatusSegment(
    text: String,
    onClick: (() -> Unit)?,
    actionLabel: Int,
    modifier: Modifier = Modifier,
) {
    StatusCell(
        onClick = onClick,
        onClickLabel = stringResource(actionLabel),
        modifier = modifier,
    ) {
        StatusText(text)
    }
}

@Composable
private fun StatusText(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = TetherTheme.colors.text3,
        // Two lines, so a large font scale wraps a long name instead of cutting the other parts.
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}

@Composable
private fun modeLabel(mode: String?): String =
    when (mode) {
        "plan" -> stringResource(R.string.status_mode_plan)
        "ask" -> stringResource(R.string.status_mode_ask)
        "accept_edits" -> stringResource(R.string.status_mode_accept_edits)
        "auto" -> stringResource(R.string.status_mode_auto)
        BYPASS_MODE -> stringResource(R.string.status_mode_bypass)
        else -> stringResource(R.string.status_unknown)
    }
