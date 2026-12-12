package app.tether.session.context

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.home.formatTokens
import app.tether.settings.SettingsPage

/**
 * The Context screen: the share of the window in use, a sentence first, then one row per part of
 * the context with a thin bar. [state] holds the loading, empty, and failure states.
 */
@Composable
fun ContextScreen(
    state: ContextUiState,
    onRetry: () -> Unit,
    onBack: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.context_help_context_title), onBack = onBack) {
        val report = state.report
        when {
            state.failed ->
                RetryBlock(stringResource(R.string.context_help_context_failed), onRetry)
            state.loading -> LoadingLine(stringResource(R.string.context_help_loading_context))
            report == null -> Unit
            report.usedTokens == 0L ->
                Text(
                    text = stringResource(R.string.context_help_context_empty),
                    style = MaterialTheme.typography.bodyMedium,
                    color = TetherTheme.colors.text2,
                )
            else -> ContextBody(report)
        }
    }
}

/** The error sentence and a Retry button. */
@Composable
internal fun RetryBlock(
    message: String,
    onRetry: () -> Unit,
) {
    InlineBanner(text = message, tone = BannerTone.Danger)
    SecondaryButton(
        label = stringResource(R.string.context_help_retry),
        onClick = onRetry,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** A spinner that TalkBack names by [label]. */
@Composable
internal fun LoadingLine(label: String) {
    CircularProgressIndicator(
        modifier =
            Modifier
                .padding(TetherSpace.space4)
                .semantics { contentDescription = label },
        color = TetherTheme.colors.text3,
    )
}

/** The total sentence, the estimate note, then one bar per part. */
@Composable
private fun ContextBody(report: ContextReport) {
    Text(
        text = headline(report),
        style = MaterialTheme.typography.titleLarge,
        color = TetherTheme.colors.text,
    )
    Text(
        text = stringResource(R.string.context_help_estimate_note),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
    SectionTitle(text = stringResource(R.string.context_help_sections_title))
    val total = report.partsTotal
    ListGroup {
        report.parts.forEach { part ->
            ContextPartRow(part = part, window = report.window, total = total)
        }
    }
}

/** "34% of the context window used, 68k of 200k tokens", or the tokens alone with no window. */
@Composable
private fun headline(report: ContextReport): String {
    val used = formatTokens(report.usedTokens)
    val window = report.window
    val percent = report.percent
    return if (window != null && percent != null) {
        stringResource(R.string.context_help_headline, percent, used, formatTokens(window))
    } else {
        stringResource(R.string.context_help_used_no_window, used)
    }
}

/** One part: its name, its size, and its bar. The row reads as one item to TalkBack. */
@Composable
private fun ContextPartRow(
    part: ContextPart,
    window: Long?,
    total: Long,
) {
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .semantics(mergeDescendants = true) {}
                .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = partLabel(part.name),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
                modifier = Modifier.weight(1f),
            )
            Text(
                text =
                    stringResource(
                        R.string.context_help_part_tokens,
                        formatTokens(part.approxTokens),
                    ),
                style = MaterialTheme.typography.labelMedium,
                color = TetherTheme.colors.text2,
            )
        }
        PartBar(fraction = partFraction(part.approxTokens, window, total))
    }
}

/** A thin track with a filled share. Decorative: the row text carries the value. */
@Composable
private fun PartBar(fraction: Float) {
    Box(
        modifier =
            Modifier
                .fillMaxWidth()
                .height(TetherSpace.space1)
                .clip(RoundedCornerShape(TetherRadius.full))
                .background(TetherTheme.colors.line),
    ) {
        Box(
            modifier =
                Modifier
                    .fillMaxWidth(fraction)
                    .fillMaxHeight()
                    .background(TetherTheme.colors.text2),
        )
    }
}

/** The name for a core part. Unknown names show as the core gives them. */
@Composable
private fun partLabel(name: String): String =
    when (name) {
        "Tool definitions" -> stringResource(R.string.context_help_section_tools)
        "Attached files" -> stringResource(R.string.context_help_section_attached)
        "user" -> stringResource(R.string.context_help_section_user)
        "assistant" -> stringResource(R.string.context_help_section_assistant)
        "tool" -> stringResource(R.string.context_help_section_tool)
        else -> name
    }
