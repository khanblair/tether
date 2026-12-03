package app.tether.session.cards

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.core.generated.MessagePartView
import app.tether.core.generated.MessageView
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSpace
import app.tether.session.tools.ToolCardSurface
import org.json.JSONArray
import org.json.JSONObject

/** One finding rendered by the review card. */
data class ReviewFindingCardModel(
    val severity: ReviewSeverity,
    val file: String,
    val line: Int,
    val text: String,
)

/** The review message payload rendered in the transcript. */
data class ReviewCardModel(
    val summary: String,
    val findings: List<ReviewFindingCardModel>,
    val model: String?,
    val truncated: Boolean,
)

/** Severity labels from the core, ordered from blocking to informational. */
enum class ReviewSeverity {
    Error,
    Warning,
    Note,
}

/** Renders a persisted review note, or the normal quiet system-note text. */
@Composable
internal fun ReviewSystemNote(
    message: MessageView,
    fallbackText: String,
    modifier: Modifier,
    onOpenFinding: ((String, Int) -> Unit)?,
) {
    val review =
        message.parts
            .filterIsInstance<MessagePartView.Text>()
            .firstNotNullOfOrNull { parseReviewCard(it.text) }
    if (review == null) {
        Text(
            text = fallbackText,
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text2,
            modifier = modifier.padding(horizontal = TetherSpace.space4),
        )
    } else {
        ReviewCard(review = review, onOpenFinding = onOpenFinding, modifier = modifier)
    }
}

/** Parses the JSON stored by the core in a review system note. */
fun parseReviewCard(text: String): ReviewCardModel? =
    runCatching {
        val json = JSONObject(text)
        if (json.optString("kind") != REVIEW_KIND) return null
        val findings = parseFindings(json.optJSONArray("findings") ?: JSONArray())
        ReviewCardModel(
            summary = json.optString("summary").trim().takeIf(String::isNotEmpty) ?: return null,
            findings = findings.sortedBy(ReviewFindingCardModel::severity),
            model = json.optString("model").trim().takeIf(String::isNotEmpty),
            truncated = json.optBoolean("truncated", false),
        )
    }.getOrNull()

private fun parseFindings(values: JSONArray): List<ReviewFindingCardModel> =
    buildList {
        for (index in 0 until values.length()) {
            val item = values.optJSONObject(index) ?: continue
            val file = item.optString("file").trim()
            val line = item.optInt("line", 0)
            val text = item.optString("text").trim()
            if (file.isNotEmpty() && line > 0 && text.isNotEmpty()) {
                add(
                    ReviewFindingCardModel(
                        severity = item.optString("severity").toReviewSeverity(),
                        file = file,
                        line = line,
                        text = text,
                    ),
                )
            }
        }
    }

private fun String.toReviewSeverity(): ReviewSeverity =
    when (lowercase()) {
        "block", "error" -> ReviewSeverity.Error
        "warn", "warning" -> ReviewSeverity.Warning
        else -> ReviewSeverity.Note
    }

/** A persisted review result with findings that open the file viewer at their line. */
@Composable
fun ReviewCard(
    review: ReviewCardModel,
    onOpenFinding: ((String, Int) -> Unit)?,
    modifier: Modifier = Modifier,
) {
    ToolCardSurface(modifier = modifier) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.review_title),
                style = MaterialTheme.typography.titleSmall,
                color = TetherTheme.colors.text,
                modifier = Modifier.semantics { heading() },
            )
            Text(
                text = review.summary,
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text,
            )
            if (review.truncated) {
                Text(
                    text = stringResource(R.string.review_truncated),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
            if (review.findings.isEmpty()) {
                Text(
                    text = stringResource(R.string.review_no_findings),
                    style = MaterialTheme.typography.bodyMedium,
                    color = TetherTheme.colors.text2,
                )
            } else {
                Text(
                    text = stringResource(R.string.review_findings),
                    style = MaterialTheme.typography.labelLarge,
                    color = TetherTheme.colors.text2,
                    modifier = Modifier.semantics { heading() },
                )
                review.findings.forEach { finding ->
                    ReviewFindingRow(finding, onOpenFinding)
                }
            }
        }
    }
}

@Composable
private fun ReviewFindingRow(
    finding: ReviewFindingCardModel,
    onOpenFinding: ((String, Int) -> Unit)?,
) {
    val clickable = onOpenFinding != null
    val modifier =
        Modifier
            .fillMaxWidth()
            .then(
                if (clickable) {
                    Modifier.clickable(
                        role = Role.Button,
                        onClickLabel =
                            stringResource(R.string.review_open_file, finding.file, finding.line),
                        onClick = { onOpenFinding(finding.file, finding.line) },
                    )
                } else {
                    Modifier
                },
            ).padding(vertical = TetherSpace.space2)
    Row(modifier = modifier, verticalAlignment = Alignment.Top) {
        TetherIcon(
            icon = finding.severity.icon,
            contentDescription = stringResource(finding.severity.labelRes),
            tint = finding.severity.color(),
        )
        Column(
            modifier = Modifier.padding(start = TetherSpace.space2),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
        ) {
            Text(
                text = stringResource(finding.severity.labelRes),
                style = MaterialTheme.typography.labelMedium,
                color = finding.severity.color(),
            )
            Text(
                text = stringResource(R.string.review_finding_location, finding.file, finding.line),
                style = TetherTheme.monoLabel,
                color = TetherTheme.colors.text2,
            )
            Text(
                text = finding.text,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
        }
    }
}

private val ReviewSeverity.labelRes: Int
    get() =
        when (this) {
            ReviewSeverity.Error -> R.string.review_severity_error
            ReviewSeverity.Warning -> R.string.review_severity_warning
            ReviewSeverity.Note -> R.string.review_severity_note
        }

private val ReviewSeverity.icon
    get() =
        when (this) {
            ReviewSeverity.Error -> TetherIcons.CircleX
            ReviewSeverity.Warning -> TetherIcons.CircleDot
            ReviewSeverity.Note -> TetherIcons.CircleCheck
        }

@Composable
private fun ReviewSeverity.color(): Color =
    when (this) {
        ReviewSeverity.Error -> TetherTheme.colors.danger
        ReviewSeverity.Warning -> TetherTheme.colors.warning
        ReviewSeverity.Note -> TetherTheme.colors.text2
    }

private const val REVIEW_KIND = "review"
