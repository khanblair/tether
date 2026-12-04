package app.tether.git

/** Names one hunk: the index of its file in the diff, and its index in that file. */
data class HunkKey(
    val fileIndex: Int,
    val hunkIndex: Int,
)

/**
 * What the diff view needs to act on hunks. [reviewed] are the hunks the user marked Keep. [onKeep]
 * and [onUndo] receive the key of the hunk that was tapped.
 */
data class HunkActions(
    val reviewed: Set<HunkKey>,
    val onKeep: (HunkKey) -> Unit,
    val onUndo: (HunkKey) -> Unit,
)
