package app.tether.settings.quality

/** The body of the screen: loading, no project, a failed load, or the loaded rules. */
sealed interface QualityScreenState {
    /** The first read has not returned yet, or a retry is running. */
    data object Loading : QualityScreenState

    /** No project is open, so there are no limits to show. */
    data object NoProject : QualityScreenState

    /** The read failed. Retry is offered. */
    data class Failed(
        val failure: QualityFailure,
    ) : QualityScreenState

    /** The rules and their effective limits. */
    data class Content(
        val content: QualityContent,
    ) : QualityScreenState
}

/** Why the typed limit is not usable. Each value has one sentence in [QualityText]. */
enum class QualityInputError {
    Empty,
    NotWhole,
    OutOfRange,
}

/**
 * The edit sheet for one threshold rule. [text] is what the person typed. [saving] is true while
 * a save or reset runs. [failure] keeps the reason of the last failed save or reset.
 */
data class QualityEditor(
    val row: QualityRow,
    val text: String,
    val inputError: QualityInputError? = null,
    val saving: Boolean = false,
    val failure: QualityFailure? = null,
)

/** The whole screen state. [editor] is non-null while the edit sheet is open. */
data class QualityUiState(
    val screen: QualityScreenState,
    val editor: QualityEditor? = null,
)
