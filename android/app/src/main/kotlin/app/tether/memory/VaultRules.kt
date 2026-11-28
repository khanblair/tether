package app.tether.memory

import app.tether.memory.BodyPart.BodyLink
import app.tether.memory.BodyPart.BodyText

private val WIKI_LINK = Regex("""\[\[([^\[\]|#]+)(?:#([^\[\]|]+))?(?:\|([^\[\]]+))?]]""")
private const val FENCE = "---"
private const val TARGET_GROUP = 1
private const val HEADING_GROUP = 2
private const val ALIAS_GROUP = 3

/** The lines after the first fence: the closing fence and the one that ends the frontmatter. */
private const val FENCE_LINES = 2

/** Splits a note body into text and wiki links. Every link starts out unresolved. */
fun parseBody(body: String): List<BodyPart> {
    val parts = mutableListOf<BodyPart>()
    var last = 0
    for (match in WIKI_LINK.findAll(body)) {
        val start = match.range.first
        if (start > last) parts += BodyPart.BodyText(body.substring(last, start))
        val target = match.groupValues[TARGET_GROUP].trim()
        val heading = match.groupValues[HEADING_GROUP].trim().ifEmpty { null }
        val alias = match.groupValues[ALIAS_GROUP].trim().ifEmpty { null }
        val label = alias ?: listOfNotNull(target, heading).joinToString(" > ")
        parts +=
            BodyPart.BodyLink(
                target = target,
                heading = heading,
                label = label,
                resolved = false,
                resolvedPath = null,
            )
        last = match.range.last + 1
    }
    if (last < body.length) parts += BodyPart.BodyText(body.substring(last))
    return parts
}

/**
 * Marks each link resolved when the core reports its target as found, and copies the path the core
 * resolved it to. [outgoing] is the core's list of links written in the note. A link the core did
 * not list, or lists without a path, stays unresolved.
 */
fun resolveBodyLinks(
    parts: List<BodyPart>,
    outgoing: List<VaultLink>,
): List<BodyPart> =
    parts.map { part ->
        if (part !is BodyPart.BodyLink) {
            part
        } else {
            val found =
                outgoing.firstOrNull {
                    it.target.trim() == part.target &&
                        it.heading?.trim() == part.heading
                }
            val path = found?.resolvedPath
            part.copy(resolved = found?.resolved == true && path != null, resolvedPath = path)
        }
    }

/** The Markdown after the frontmatter block, or the whole [source] when it has none. */
fun noteBody(source: String): String {
    val lines = source.lines()
    val close = lines.drop(1).indexOfFirst { it.trim() == FENCE }
    val framed = lines.firstOrNull()?.trim() == FENCE && close >= 0
    return if (framed) {
        lines
            .drop(
                close + FENCE_LINES,
            ).joinToString("\n")
            .trimStart('\n')
    } else {
        source
    }
}

/**
 * The reason a note path cannot be used, or null when it can. A note path is relative, ends in
 * `.md`, and has no empty or dot-prefixed folder or file name, so `.obsidian` is never written.
 */
fun vaultPathProblem(path: String): AreaProblem? {
    val trimmed = path.trim()
    val segments = trimmed.split('/')
    val valid =
        trimmed.endsWith(".md") &&
            trimmed.length > MD_SUFFIX.length &&
            segments.all { it.isNotEmpty() && !it.startsWith(".") && it != ".." }
    return if (valid) null else AreaProblem.InvalidPath
}

private const val MD_SUFFIX = ".md"

/** The note the core keeps up to date as a catalog of every note. */
const val INDEX_NOTE = "index.md"

/** The append-only log note. It can be added to, never replaced. */
const val LOG_NOTE = "log.md"

/**
 * The order of the Notes list: the index first, the log second, then every other note by path.
 * This is a pure function so the order can be tested without the core.
 */
fun sortVaultNotes(notes: List<VaultNote>): List<VaultNote> =
    notes.sortedWith(compareBy<VaultNote> { standardRank(it.path) }.thenBy { it.path })

private fun standardRank(path: String): Int =
    when (path) {
        INDEX_NOTE -> 0
        LOG_NOTE -> 1
        else -> 2
    }

/** The URL prefix of a note link in the Markdown. The number after it is the link's part index. */
const val VAULT_NOTE_SCHEME = "vault-note:"

private val WHITESPACE_RUN = Regex("\\s+")

/**
 * The note body as Markdown for the shared renderer. A resolved link becomes a Markdown link to
 * its index in [parts]. A missing link becomes plain text formatted by [missingFormat].
 */
fun noteToMarkdown(
    parts: List<BodyPart>,
    missingFormat: String,
): String =
    parts
        .mapIndexed { index, part ->
            when (part) {
                is BodyText -> part.text
                is BodyLink -> linkMarkdown(part, index, missingFormat)
            }
        }.joinToString("")

private fun linkMarkdown(
    link: BodyLink,
    index: Int,
    missingFormat: String,
): String {
    if (!link.resolved) return missingFormat.format(link.label)
    val label =
        link.label
            .filterNot { it == '[' || it == ']' }
            .replace(WHITESPACE_RUN, " ")
            .trim()
    return if (label.isEmpty()) "" else "[$label]($VAULT_NOTE_SCHEME$index)"
}

/** The link that a note link URL points to, or null when the URL is not a note link in [parts]. */
fun linkAt(
    parts: List<BodyPart>,
    url: String,
): BodyLink? {
    val index = url.removePrefix(VAULT_NOTE_SCHEME).toIntOrNull()
    val isNoteLink = url.startsWith(VAULT_NOTE_SCHEME)
    return if (isNoteLink && index != null) parts.getOrNull(index) as? BodyLink else null
}
