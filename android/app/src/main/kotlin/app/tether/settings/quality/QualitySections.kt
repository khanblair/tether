package app.tether.settings.quality

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

private const val SKELETON_ROWS = 4
private const val SKELETON_LABEL_WIDTH = 0.6f

/** The loaded rules: the summary line, then the smell rules and the slop rules. */
@Composable
internal fun QualityContentList(
    content: QualityContent,
    onOpen: (String) -> Unit,
) {
    if (!content.gateEnabled) {
        InlineBanner(
            text = stringResource(R.string.quality_gate_off),
            tone = BannerTone.Warning,
            modifier =
                Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
        )
    }
    Text(
        text = qualitySummary(content),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
        modifier = Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
    )
    SectionTitle(text = stringResource(R.string.quality_section_smell))
    RuleGroup(rows = content.smell, onOpen = onOpen)
    SectionTitle(text = stringResource(R.string.quality_section_slop))
    RuleGroup(rows = content.slop, onOpen = onOpen)
}

/** The first line: "12 smell rules and 13 slop rules are on." */
@Composable
private fun qualitySummary(content: QualityContent): String {
    val smell = content.onCount(QualityFamily.Smell)
    val slop = content.onCount(QualityFamily.Slop)
    return stringResource(
        R.string.quality_summary,
        pluralStringResource(R.plurals.quality_smell_rules, smell, smell),
        pluralStringResource(R.plurals.quality_slop_rules, slop, slop),
    )
}

@Composable
private fun RuleGroup(
    rows: List<QualityRow>,
    onOpen: (String) -> Unit,
) {
    ListGroup {
        rows.forEachIndexed { index, row ->
            if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
            RuleRow(row = row, onOpen = onOpen)
        }
    }
}

/**
 * One rule. A rule with a limit opens the edit sheet. A rule with only an on or off state is shown
 * read-only, because the core has no setter for it yet.
 */
@Composable
private fun RuleRow(
    row: QualityRow,
    onOpen: (String) -> Unit,
) {
    val text = QualityCatalog.textFor(row.ruleId)
    val name = text?.let { stringResource(it.nameRes) } ?: row.ruleId
    val description = text?.let { stringResource(it.descriptionRes) }.orEmpty()
    val threshold = row.threshold
    val limit = row.limit
    val unit = threshold?.let { stringResource(it.unitRes) }.orEmpty()
    val state =
        when {
            !row.enabled -> stringResource(R.string.quality_state_off)
            threshold != null && limit != null ->
                stringResource(R.string.quality_limit_value, limit, unit)
            else -> stringResource(R.string.quality_state_on)
        }
    ListRow(
        title = name,
        subtitle = description,
        onClick = if (threshold != null) ({ onOpen(row.ruleId) }) else null,
        trailing = {
            Text(
                text = state,
                style = MaterialTheme.typography.labelLarge,
                color = TetherTheme.colors.text2,
            )
        },
    )
}

/** The loading state: grey bars in place of the rows, and one spoken label for the group. */
@Composable
internal fun QualitySkeleton() {
    val label = stringResource(R.string.quality_loading)
    ListGroup(modifier = Modifier.semantics { contentDescription = label }) {
        repeat(SKELETON_ROWS) { index ->
            if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
            Column(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .height(TetherSize.touchMin)
                        .padding(horizontal = TetherSpace.space4),
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    modifier =
                        Modifier
                            .fillMaxWidth(SKELETON_LABEL_WIDTH)
                            .height(TetherSpace.space3)
                            .clip(RoundedCornerShape(TetherRadius.sm))
                            .background(TetherTheme.colors.surfaceSunken),
                )
            }
        }
    }
}
