package app.tether.platform

/** The longest glimpse that fits on the one collapsed line of a notification, in characters. */
internal const val GLIMPSE_LINE_MAX = 120

/** The longest glimpse shown when a notification is expanded, in characters. */
internal const val GLIMPSE_TEXT_MAX = 500

private const val GLIMPSE_LINES_MAX = 6
private const val ELLIPSIS = "…"

private val FENCE = Regex("^\\s*(```|~~~)")
private val HEADING = Regex("^\\s*#{1,6}\\s+")
private val QUOTE = Regex("^\\s*>\\s?")
private val BULLET = Regex("^\\s*([-*+]|\\d+[.)])\\s+")
private val TABLE_RULE = Regex("^\\s*\\|?\\s*:?-{2,}[-|:\\s]*$")
private val IMAGE = Regex("!\\[([^\\]]*)]\\([^)]*\\)")
private val LINK = Regex("\\[([^\\]]*)]\\([^)]*\\)")
private val BOLD = Regex("(\\*\\*|__)(.+?)\\1")
private val ITALIC = Regex("(?<![\\w*])\\*(?!\\s)(.+?)(?<!\\s)\\*(?![\\w*])")
private val CODE = Regex("`([^`]*)`")
private val SPACES = Regex("\\s+")

/**
 * One line that tells what a reply says, for the collapsed notification: the Markdown marks are
 * gone, the lines run together, and a long reply ends in an ellipsis at a word boundary. Empty when
 * the reply holds no prose.
 */
internal fun glimpseLine(markdown: String): String =
    clip(proseLines(markdown).joinToString(" ") { it.text }, GLIMPSE_LINE_MAX)

/**
 * A few lines of a reply for the expanded notification: the Markdown marks are gone, a list item
 * keeps a bullet, code blocks are left out, and the end is clipped at a word boundary. Empty when
 * the reply holds no prose.
 */
internal fun glimpseText(markdown: String): String =
    clip(
        proseLines(markdown)
            .take(GLIMPSE_LINES_MAX)
            .joinToString("\n") { if (it.bullet) "• ${it.text}" else it.text },
        GLIMPSE_TEXT_MAX,
    )

private class GlimpseLine(
    val text: String,
    val bullet: Boolean,
)

/** The prose lines of [markdown] without the marks. Fenced code and table rules are skipped. */
private fun proseLines(markdown: String): List<GlimpseLine> {
    var inFence = false
    val lines = mutableListOf<GlimpseLine>()
    for (raw in markdown.lineSequence()) {
        if (FENCE.containsMatchIn(raw)) {
            inFence = !inFence
        } else if (!inFence && !TABLE_RULE.containsMatchIn(raw)) {
            val bullet = BULLET.containsMatchIn(raw)
            val text = stripMarks(raw.replace(HEADING, "").replace(QUOTE, "").replace(BULLET, ""))
            if (text.isNotEmpty()) lines += GlimpseLine(text, bullet)
        }
    }
    return lines
}

private fun stripMarks(line: String): String =
    line
        .replace(IMAGE, "$1")
        .replace(LINK, "$1")
        .replace(BOLD, "$2")
        .replace(ITALIC, "$1")
        .replace(CODE, "$1")
        .replace(SPACES, " ")
        .trim()

/** [text] cut to [limit] characters at a word boundary, with an ellipsis when it was cut. */
private fun clip(
    text: String,
    limit: Int,
): String {
    if (text.length <= limit) return text
    val room = text.take(limit - 1)
    val space = room.lastIndexOfAny(charArrayOf(' ', '\n'))
    val cut = if (space > limit / 2) room.take(space) else room
    return cut.trimEnd() + ELLIPSIS
}

/**
 * The result text a notice may show: nothing when the person turned the glimpse off, otherwise the
 * reply of a turn that worked or the message of one that failed.
 */
internal fun noticeResultText(
    enabled: Boolean,
    ok: Boolean,
    reply: String,
    message: String,
): String =
    when {
        !enabled -> ""
        ok -> reply
        else -> message
    }
