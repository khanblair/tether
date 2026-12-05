package app.tether.git.commit

/** Where the drafted message is in its load. */
enum class DraftPhase {
    /** The core is drafting the message. The field is not shown yet. */
    Loading,

    /** The draft loaded, or the user is typing. */
    Ready,

    /** The draft failed. The user can type a message or try again. */
    Failed,
}

/**
 * What the commit sheet shows. [findings] belong to [checkedMessage]; until the two match, the
 * check for the current text has not finished, so Commit stays off.
 */
data class CommitDraftUiState(
    val phase: DraftPhase = DraftPhase.Loading,
    val message: String = "",
    val findings: List<CommitFinding> = emptyList(),
    val checkedMessage: String? = null,
    val checkFailed: Boolean = false,
) {
    /** True when the findings on screen were read for the text in the field. */
    val isChecked: Boolean
        get() = checkedMessage == message

    /** True when the text is not empty, its check worked, and no finding blocks it. */
    val canCommit: Boolean
        get() =
            message.isNotBlank() &&
                isChecked &&
                !checkFailed &&
                findings.none { it.blocking }
}
