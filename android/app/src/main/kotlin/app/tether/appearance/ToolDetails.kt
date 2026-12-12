package app.tether.appearance

import androidx.compose.runtime.staticCompositionLocalOf

/**
 * How much of the agent's tool activity the transcript shows. [Compact] shows a finished command
 * or lookup as one quiet line and merges lookups; [Full] shows every call as its own card.
 * Approvals, running calls, and failures show in full in both.
 */
enum class ToolDetails {
    Compact,
    Full,
}

/** The tool details choice for the whole app, provided once at the root. */
val LocalToolDetails = staticCompositionLocalOf { ToolDetails.Compact }
