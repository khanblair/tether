package app.tether.updates

private const val SHORT_SHA = 7
private const val LABEL_MAX = 40

private val HTML_COMMENT = Regex("<!--.*?-->", RegexOption.DOT_MATCHES_ALL)

private const val REPO = "https://github\\.com/[\\w.-]+/[\\w.-]+"
private val ISSUE_URL = Regex("$REPO/(?:pull|issues)/(\\d+)(?:[#?/].*)?")
private val COMPARE_URL = Regex("$REPO/compare/([^?#\\s]+)")
private val COMMIT_URL = Regex("$REPO/commit/([0-9a-f]{7,40})")
private val TAG_URL = Regex("$REPO/releases/tag/([^?#\\s]+)")

/**
 * One token that needs care, tried in this order at each position: a code span and an existing
 * link (both kept as they are), a URL in angle brackets, a bare URL, and an `@name` mention.
 */
private val TOKEN =
    Regex(
        "(`[^`]*`)|(\\[[^\\]]*]\\([^)\\s]*\\))|<(https?://[^\\s<>]+)>|" +
            "(https?://[^\\s<>\\])]+)|((?<![\\w/.@-])@[A-Za-z0-9][A-Za-z0-9-]{0,38}(?![\\w-]))",
    )

/** The numbers of the groups in [TOKEN]. */
private const val CODE = 1
private const val LINK = 2
private const val ANGLED = 3
private const val BARE = 4
private const val MENTION = 5

private const val TRAILING_PUNCTUATION = ".,;:!?'\""

/**
 * Turns a GitHub release body into Markdown that the app draws well. GitHub writes the body for a
 * web page that links bare URLs and mentions by itself, and the app's Markdown view does not, so
 * this does it here: a pull request or issue URL becomes `#12`, a compare URL its range, a commit
 * URL its short hash, a tag URL its tag, any other URL its address cut to a short label, and
 * `@name` a link to that GitHub profile. HTML comments are dropped and a run of blank lines
 * shrinks to one. Code spans, fenced code, and links that already have text stay as they are.
 * Pure: the same text always gives the same result.
 */
internal fun releaseNotesMarkdown(raw: String): String {
    var inFence = false
    var lastBlank = false
    val out = mutableListOf<String>()
    for (line in HTML_COMMENT.replace(raw, "").lines()) {
        val fence = line.trimStart().startsWith("```")
        if (fence) inFence = !inFence
        val blank = !fence && !inFence && line.isBlank()
        if (blank && lastBlank) continue
        lastBlank = blank
        out += if (fence || inFence) line else linkifyLine(line.trimEnd())
    }
    return out.joinToString("\n").trim()
}

private fun linkifyLine(line: String): String =
    TOKEN.replace(line) { match ->
        val group = match.groupValues
        when {
            group[CODE].isNotEmpty() || group[LINK].isNotEmpty() -> match.value
            group[ANGLED].isNotEmpty() -> markdownLink(group[ANGLED])
            group[BARE].isNotEmpty() -> bareUrl(group[BARE])
            else -> "[${group[MENTION]}](https://github.com/${group[MENTION].removePrefix("@")})"
        }
    }

/** A bare URL as a link. Punctuation that ends a sentence stays outside the link. */
private fun bareUrl(url: String): String {
    val clean = url.trimEnd { it in TRAILING_PUNCTUATION }
    return markdownLink(clean) + url.substring(clean.length)
}

private fun markdownLink(url: String): String = "[${linkLabel(url)}]($url)"

/** The text to show for a URL: the short GitHub form when there is one, else a cut address. */
private fun linkLabel(url: String): String =
    ISSUE_URL.matchEntire(url)?.let { "#${it.groupValues[1]}" }
        ?: COMPARE_URL.matchEntire(url)?.groupValues?.get(1)
        ?: COMMIT_URL.matchEntire(url)?.let { it.groupValues[1].take(SHORT_SHA) }
        ?: TAG_URL.matchEntire(url)?.groupValues?.get(1)
        ?: shortAddress(url)

private fun shortAddress(url: String): String {
    val bare = url.substringAfter("://").removePrefix("www.").trimEnd('/')
    return if (bare.length <= LABEL_MAX) bare else bare.take(LABEL_MAX - 1) + "…"
}
