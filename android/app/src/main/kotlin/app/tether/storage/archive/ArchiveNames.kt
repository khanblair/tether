package app.tether.storage.archive

import app.tether.storage.NotArchived

/** The longest project name part of a suggested file name. */
const val SUGGESTED_NAME_MAX_CHARS = 80

/** The fallback name when the project name has no usable characters. */
private const val FALLBACK_NAME = "project"

/** How many entries the "not in the saved file" list shows before "and more". */
const val NOT_ARCHIVED_SHOWN = 5

/**
 * The file name offered to the save picker: the project name with only letters, digits, spaces,
 * dashes, dots and underscores kept, at most [SUGGESTED_NAME_MAX_CHARS] characters, plus `.zip`.
 * A name with nothing left becomes `project.zip`.
 */
fun suggestedArchiveName(projectName: String): String {
    val kept =
        projectName
            .filter { it.isLetterOrDigit() || it == ' ' || it == '-' || it == '.' || it == '_' }
            .trim()
            .take(SUGGESTED_NAME_MAX_CHARS)
            .trim()
    return kept.ifEmpty { FALLBACK_NAME } + ".zip"
}

/** The entries the "not in the saved file" warning shows, and whether more were left out. */
data class NotArchivedSummary(
    val shown: List<NotArchived>,
    val hasMore: Boolean,
)

/**
 * The largest [NOT_ARCHIVED_SHOWN] entries, biggest first. [NotArchivedSummary.hasMore] is true
 * when more entries exist.
 */
fun summarizeNotArchived(entries: List<NotArchived>): NotArchivedSummary {
    val sorted = entries.sortedByDescending { it.bytes }
    return NotArchivedSummary(
        shown = sorted.take(NOT_ARCHIVED_SHOWN),
        hasMore = sorted.size > NOT_ARCHIVED_SHOWN,
    )
}
