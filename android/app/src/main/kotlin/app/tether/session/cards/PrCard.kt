package app.tether.session.cards

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus
import app.tether.session.tools.ToolCardSurface
import app.tether.session.tools.ToolHeader
import app.tether.session.tools.ToolStatusLine
import org.json.JSONArray
import org.json.JSONObject

/** The state shown by a pull request tool card. */
data class PrCardModel(
    val title: String?,
    val number: Long?,
    val state: PrState?,
    val base: String?,
    val head: String?,
    val url: String?,
    val checks: CheckSummary?,
    val comments: Int?,
)

enum class PrState {
    Open,
    Merged,
    Closed,
    Draft,
}

data class CheckSummary(
    val passed: Int,
    val failed: Int,
    val pending: Int,
)

/** Parses the JSON returned by `pr_create` and `pr_status`. */
fun parsePrCard(text: String): PrCardModel? =
    runCatching {
        val json = JSONObject(text)
        val checks = json.optJSONArray("checks")?.let(::parseChecks)
        val comments = json.optJSONObject("comments")?.let { it.optInt("count", -1) }
        PrCardModel(
            title = json.optString("title").trim().takeIf(String::isNotEmpty),
            number = json.longOrNull("number"),
            state = json.optString("state").toPrState(json.optBoolean("draft", false)),
            base = json.optString("base").trim().takeIf(String::isNotEmpty),
            head = json.optString("head").trim().takeIf(String::isNotEmpty),
            url = json.optString("url").trim().takeIf(String::isNotEmpty),
            checks = checks,
            comments = comments?.takeIf { it >= 0 },
        )
    }.getOrNull()?.takeIf { model -> model.hasContent() }

private fun parseChecks(values: JSONArray): CheckSummary {
    var passed = 0
    var failed = 0
    var pending = 0
    for (index in 0 until values.length()) {
        val check = values.optJSONObject(index) ?: continue
        val status = check.optString("status")
        val conclusion = check.optString("conclusion")
        when {
            conclusion in PASSED_CONCLUSIONS -> passed++
            conclusion in FAILED_CONCLUSIONS -> failed++
            status == "completed" && conclusion.isNotBlank() -> failed++
            else -> pending++
        }
    }
    return CheckSummary(passed, failed, pending)
}

private fun String.toPrState(draft: Boolean): PrState? =
    when {
        draft -> PrState.Draft
        equals("merged", ignoreCase = true) -> PrState.Merged
        equals("closed", ignoreCase = true) -> PrState.Closed
        equals("open", ignoreCase = true) -> PrState.Open
        else -> null
    }

private fun JSONObject.longOrNull(name: String): Long? =
    optLong(name, Long.MIN_VALUE).takeUnless { it == Long.MIN_VALUE || it <= 0L }

private fun PrCardModel.hasContent(): Boolean =
    title != null ||
        number != null ||
        state != null ||
        base != null ||
        head != null ||
        url != null ||
        checks != null ||
        comments != null

/** A structured pull request card, with a safe GitHub link when the payload provides one. */
@Composable
fun PrCard(
    call: ToolCallUi,
    modifier: Modifier = Modifier,
) {
    val model = parsePrCard(call.output)
    if (model == null) {
        GenericPrFallback(call, modifier)
        return
    }
    val context = LocalContext.current
    ToolCardSurface(modifier = modifier) {
        ToolHeader(
            icon = TetherIcons.GitBranch,
            expandable = false,
            expanded = false,
            onToggle = {},
        ) {
            Text(titleText(model), style = MaterialTheme.typography.titleSmall)
            ToolStatusLine(status = call.status, animateRunning = call.status == ToolStatus.Running)
        }
        Column(
            modifier =
                Modifier.padding(
                    horizontal = TetherSpace.space4,
                    vertical = TetherSpace.space2,
                ),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            model.state?.let { state ->
                Text(stringResource(state.labelRes), color = state.color())
            }
            model.base?.let { Text(stringResource(R.string.pr_branch_base, it)) }
            model.head?.let { Text(stringResource(R.string.pr_branch_head, it)) }
            model.checks?.let { checks ->
                Text(
                    pluralStringResource(
                        R.plurals.pr_checks_summary,
                        checks.passed + checks.failed + checks.pending,
                        checks.passed,
                        checks.failed,
                        checks.pending,
                    ),
                )
            }
            model.comments?.let {
                Text(pluralStringResource(R.plurals.pr_comments_count, it, it))
            }
            validGithubUrl(model.url)?.let { url ->
                TetherTextButton(
                    label = stringResource(R.string.pr_open_github),
                    onClick = {
                        context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
                    },
                )
            }
        }
    }
}

@Composable
private fun GenericPrFallback(
    call: ToolCallUi,
    modifier: Modifier,
) {
    ToolCardSurface(modifier = modifier) {
        ToolHeader(
            icon = TetherIcons.GitBranch,
            expandable = call.output.isNotEmpty(),
            expanded = false,
            onToggle = {},
        ) {
            Text(
                text = stringResource(R.string.review_title),
                style = MaterialTheme.typography.titleSmall,
            )
            ToolStatusLine(status = call.status, animateRunning = call.status == ToolStatus.Running)
        }
    }
}

@Composable
private fun titleText(model: PrCardModel): String =
    model.number?.let { number -> "#$number ${model.title.orEmpty()}".trim() }
        ?: model.title
        ?: stringResource(R.string.review_title)

private fun validGithubUrl(url: String?): String? =
    url?.takeIf {
        val parsed = it.toUri()
        parsed.scheme == "https" &&
            parsed.host == "github.com" &&
            parsed.path.orEmpty().isNotBlank()
    }

private val PrState.labelRes: Int
    get() =
        when (this) {
            PrState.Open -> R.string.pr_state_open
            PrState.Merged -> R.string.pr_state_merged
            PrState.Closed -> R.string.pr_state_closed
            PrState.Draft -> R.string.pr_state_draft
        }

@Composable
private fun PrState.color() =
    when (this) {
        PrState.Open -> TetherTheme.colors.success
        PrState.Merged -> TetherTheme.colors.accent
        PrState.Closed -> TetherTheme.colors.danger
        PrState.Draft -> TetherTheme.colors.text2
    }

private val PASSED_CONCLUSIONS = setOf("success", "neutral", "skipped")
private val FAILED_CONCLUSIONS = setOf("failure", "cancelled", "timed_out", "action_required")
