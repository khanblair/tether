package app.tether.files

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import app.tether.core.generated.HighlightKindView
import app.tether.core.generated.HighlightSpanView
import app.tether.design.tokens.TetherSyntaxColors

/** Files with more lines than this show plain text. */
const val SYNTAX_MAX_LINES = 5_000

/** Files with more characters than this show plain text. */
const val SYNTAX_MAX_CHARS = 300_000

/** A range of UTF-16 indices in one line, with the syntax class that colors it. */
data class ColoredRange(
    val start: Int,
    val end: Int,
    val kind: HighlightKindView,
)

/** True when [text] is too large to color, so the viewer shows it as plain text. */
fun isTooLargeForSyntax(text: String): Boolean =
    text.length > SYNTAX_MAX_CHARS || sourceLines(text).size > SYNTAX_MAX_LINES

/**
 * The core's spans of [line] as UTF-16 ranges. The core counts columns in characters (code
 * points), so each column is converted to a UTF-16 index. A span that is empty, starts past the
 * end of the line, or ends past it is ignored. A span that overlaps an earlier one is ignored too.
 */
fun coloredRanges(
    line: String,
    spans: List<HighlightSpanView>,
): List<ColoredRange> {
    val codePoints = line.codePointCount(0, line.length)
    val ranges = mutableListOf<ColoredRange>()
    var covered = 0
    for (span in spans.sortedBy { it.startCol }) {
        val startCol = span.startCol.toInt()
        val endCol = span.endCol.toInt()
        if (startCol < endCol && endCol <= codePoints) {
            val start = line.offsetByCodePoints(0, startCol)
            val end = line.offsetByCodePoints(0, endCol)
            if (start >= covered) {
                ranges += ColoredRange(start, end, span.kind)
                covered = end
            }
        }
    }
    return ranges
}

/** The syntax color of [kind]. A constant uses the number color, as the tokens have no constant. */
fun syntaxColorOf(
    kind: HighlightKindView,
    colors: TetherSyntaxColors,
): Color =
    when (kind) {
        HighlightKindView.KEYWORD -> colors.keyword
        HighlightKindView.STRING -> colors.string
        HighlightKindView.COMMENT -> colors.comment
        HighlightKindView.NUMBER, HighlightKindView.CONSTANT -> colors.number
        HighlightKindView.TYPE -> colors.type
        HighlightKindView.FUNCTION -> colors.function
        HighlightKindView.PUNCTUATION -> colors.punctuation
        HighlightKindView.PLAIN -> colors.variable
    }

/** The line as text with each colored range styled. Text outside the ranges stays plain. */
fun syntaxAnnotatedString(
    line: String,
    spans: List<HighlightSpanView>,
    colors: TetherSyntaxColors,
): AnnotatedString =
    buildAnnotatedString {
        var cursor = 0
        for (range in coloredRanges(line, spans)) {
            append(line.substring(cursor, range.start))
            val style = SpanStyle(color = syntaxColorOf(range.kind, colors))
            withStyle(style) { append(line.substring(range.start, range.end)) }
            cursor = range.end
        }
        append(line.substring(cursor))
    }
