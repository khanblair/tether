package app.tether.git

import app.tether.core.generated.HunkInput
import app.tether.core.generated.HunkLineInput

/** Why an undo failed: the file changed since the diff was read, or another core error. */
enum class HunkUndoProblem {
    FileChanged,
    Failed,
}

/** An undo failed with [problem]. [cause] is the core error, when there is one. */
class HunkUndoException(
    val problem: HunkUndoProblem,
    cause: Throwable? = null,
) : Exception(cause)

/** The core input for this hunk, or null when its header cannot be read. */
fun DiffHunk.toHunkInput(): HunkInput? {
    val start = hunkStartOf(header) ?: return null
    return HunkInput(
        oldStart = start.oldStart.toUInt(),
        oldLen = start.oldCount.toUInt(),
        newStart = start.newStart.toUInt(),
        newLen = start.newCount.toUInt(),
        lines = lines.mapNotNull { it.toHunkLineInput() },
    )
}

/**
 * The core line for one diff line. The no-newline note is not a line of the hunk, so it has no
 * core line and maps to null.
 */
fun DiffLineModel.toHunkLineInput(): HunkLineInput? =
    when (kind) {
        DiffLineKind.Context -> HunkLineInput.Context(text)
        DiffLineKind.Added -> HunkLineInput.Added(text)
        DiffLineKind.Removed -> HunkLineInput.Removed(text)
        DiffLineKind.Note -> null
    }
