package app.tether.session.agent

import app.tether.appearance.ToolDetails
import app.tether.session.tools.FullOutputState

/**
 * What the tool cards need: the saved calls of the transcript, the ids of the cards that are
 * expanded, and the toggle for one id. A group uses the id "group:" plus the id of its first call.
 */
data class ToolCardState(
    val persisted: Map<String, ToolCallUi>,
    val expanded: Set<String>,
    val onToggle: (String) -> Unit,
    /** Opens the preview of a file a saved edit wrote. Null hides the Preview buttons. */
    val onPreview: ((String) -> Unit)? = null,
    /** The previewable page of each saved edit call, by call id. */
    val previewPaths: Map<String, String> = emptyMap(),
    /** The latest CI progress event for the current turn. */
    val ciProgress: CiRunProgressUi? = null,
    /** The full-output load state, keyed by blob id. */
    val fullOutputStates: Map<String, FullOutputState> = emptyMap(),
    /** Loads one offloaded output by blob id. */
    val onLoadFullOutput: ((String) -> Unit)? = null,
    /** How much tool activity shows: compact lines and merged lookups, or every call as a card. */
    val details: ToolDetails = ToolDetails.Full,
) {
    companion object {
        /** No saved calls and nothing expanded. */
        val Empty = ToolCardState(emptyMap(), emptySet(), onToggle = {})
    }
}
