package app.tether.crash

private const val MASK = "[REDACTED]"

/** Header, cookie and key names whose value is a secret: the value is masked, the name stays. */
private val NAMED_VALUE =
    Regex(
        """(?i)\b(authorization|proxy-authorization|x-api-key|api[_-]?key|access[_-]?token|""" +
            """refresh[_-]?token|client[_-]?secret|token|password|passwd|secret|set-cookie|""" +
            """cookie)(\s{0,8}[:=]\s{0,8})(?:(?:bearer|basic|token)\s{1,8})?[^\s'",;&]+""",
    )

/** The user part of a URL such as `https://user:pass@host` or `https://TOKEN@host`. */
private val URL_CREDENTIALS =
    Regex("""(?i)\b([a-z][a-z0-9+.-]{0,15}://)[^\s/@:]{1,200}(?::[^\s/@]{0,200})?@""")

/**
 * Token shapes that are secret by their form alone. Every repeat is bounded or consumes its
 * run, so none of them backtracks over hostile text.
 */
private val TOKEN_SHAPES =
    listOf(
        Regex("""\bgh[pousr]_[A-Za-z0-9]{20,}"""),
        Regex("""\bgithub_pat_[A-Za-z0-9_]{20,}"""),
        Regex("""\bsk-[A-Za-z0-9_-]{16,}"""),
        Regex("""\bya29\.[A-Za-z0-9._-]{20,}"""),
        Regex("""\b1//[A-Za-z0-9._-]{20,}"""),
        Regex("""\bxox[abprs]-[A-Za-z0-9-]{10,}"""),
        Regex("""\bAKIA[0-9A-Z]{16}\b"""),
        Regex("""\b\d{8,10}:[A-Za-z0-9_-]{35}\b"""),
        Regex("""\b[MNO][A-Za-z0-9_-]{23,25}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{27,38}"""),
    )

/**
 * The crash text with secrets masked. An exception message can hold a token, a header, or a URL
 * with a password, and the report is stored and may be copied or shared. The scan is by line and
 * every pattern is linear, so it stays fast on hostile text. This is best effort: it covers the
 * shapes above and does not promise to find every credential. If the scan itself fails, only the
 * first line (the exception name and the time) is kept, so a failure never leaks the text.
 */
internal fun redactCrashText(text: String): String =
    runCatching { text.lineSequence().joinToString("\n", transform = ::redactLine) }
        .getOrElse { text.lineSequence().first().take(FALLBACK_LINE_LIMIT) }

private const val FALLBACK_LINE_LIMIT = 200

private fun redactLine(line: String): String {
    var out =
        NAMED_VALUE.replace(line) { match ->
            match.groupValues[1] + match.groupValues[2] +
                MASK
        }
    out = URL_CREDENTIALS.replace(out) { match -> match.groupValues[1] + MASK + "@" }
    for (shape in TOKEN_SHAPES) out = shape.replace(out, MASK)
    return out
}
