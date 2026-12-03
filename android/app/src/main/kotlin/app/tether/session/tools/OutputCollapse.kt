package app.tether.session.tools

/** Lines of output a finished tool or run card shows before the rest collapses. */
const val OUTPUT_COLLAPSE_LINES = 24

/**
 * The text a card shows for its output. [totalLines] counts every line, and [hiddenLines] counts
 * the lines the collapsed text leaves out. [hiddenLines] is zero when the output is expanded.
 */
data class CollapsedOutput(
    val text: String,
    val totalLines: Int,
    val hiddenLines: Int,
)

/**
 * The output split into lines. CRLF and LF both end a line, and one trailing line end does not
 * start an extra empty line. Empty output has no lines.
 */
private fun outputLines(output: String): List<String> {
    val text = output.replace("\r\n", "\n").removeSuffix("\n")
    if (text.isEmpty()) return emptyList()
    return text.split("\n")
}

/**
 * The first [OUTPUT_COLLAPSE_LINES] lines of [output], unless [expanded] is true or the output is
 * short enough to show whole. Output with more lines than that hides the rest.
 */
fun collapseOutput(
    output: String,
    expanded: Boolean,
): CollapsedOutput {
    val lines = outputLines(output)
    val shown =
        if (expanded || lines.size <= OUTPUT_COLLAPSE_LINES) {
            lines
        } else {
            lines.take(OUTPUT_COLLAPSE_LINES)
        }
    return CollapsedOutput(
        text = shown.joinToString("\n"),
        totalLines = lines.size,
        hiddenLines = lines.size - shown.size,
    )
}
