package app.tether.search

private const val SNIPPET_RADIUS = 40
private const val ELLIPSIS = "..."

/** The lowercase words of [query], split on white space, with no blanks. */
fun queryTerms(query: String): List<String> =
    query
        .trim()
        .lowercase()
        .split(Regex("\\s+"))
        .filter { it.isNotEmpty() }

/**
 * True when every word of [query] is found, in any order, in one of the [fields]. The match
 * ignores letter case. A blank query matches nothing.
 */
fun matchesQuery(
    query: String,
    vararg fields: String?,
): Boolean {
    val terms = queryTerms(query)
    if (terms.isEmpty()) return false
    val haystack = fields.filterNotNull().joinToString(" ").lowercase()
    return terms.all { haystack.contains(it) }
}

/**
 * One line of [text] around the first place a word of [query] appears, with "..." where the text
 * was cut. Positions are taken from the text as written, so odd letters cannot shift them. Line
 * breaks become spaces. It returns null when [text] is blank or has no match.
 */
fun snippetAround(
    text: String?,
    query: String,
    radius: Int = SNIPPET_RADIUS,
): String? {
    val flat = text.orEmpty().replace(Regex("\\s+"), " ").trim()
    val at =
        queryTerms(query)
            .map { flat.indexOf(it, ignoreCase = true) }
            .filter { it >= 0 }
            .minOrNull()
    if (flat.isEmpty() || at == null) return null
    val start = (at - radius).coerceAtLeast(0)
    val end = (at + radius * 2).coerceAtMost(flat.length)
    val cut = flat.substring(start, end).trim()
    return (if (start > 0) ELLIPSIS else "") + cut + (if (end < flat.length) ELLIPSIS else "")
}

/** The ranges of [text] that match a word of [query], sorted and joined where they touch. */
fun matchRanges(
    text: String,
    query: String,
): List<IntRange> {
    val found = mutableListOf<IntRange>()
    for (term in queryTerms(query)) {
        var from = text.indexOf(term, ignoreCase = true)
        while (from >= 0) {
            found += from until from + term.length
            from = text.indexOf(term, from + term.length, ignoreCase = true)
        }
    }
    val merged = mutableListOf<IntRange>()
    for (range in found.sortedBy { it.first }) {
        val last = merged.lastOrNull()
        if (last != null && range.first <= last.last + 1) {
            merged[merged.lastIndex] = last.first..maxOf(last.last, range.last)
        } else {
            merged += range
        }
    }
    return merged
}
