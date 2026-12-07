package app.tether.session.tools

import app.tether.artifacts.ARTIFACT_CREATE_TOOL
import app.tether.artifacts.parseArtifactToolResult
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus

/**
 * The id of the artifact the viewer should open by itself, or null for no open.
 *
 * The viewer opens once per chat, on the first artifact the chat makes. It opens only for a
 * create call that is live (running in this visit). A chat whose saved transcript already holds a
 * successful create has had its first artifact, so nothing opens when an old chat is reopened.
 * Returns null when [alreadyOpened] is true.
 */
internal fun artifactToAutoOpen(
    persisted: Collection<ToolCallUi>,
    live: List<ToolCallUi>,
    alreadyOpened: Boolean,
): String? =
    if (alreadyOpened || persisted.any { it.isSuccessfulCreate() }) {
        null
    } else {
        live
            .asSequence()
            .filter { it.isSuccessfulCreate() }
            .mapNotNull { parseArtifactToolResult(it.output)?.id }
            .firstOrNull()
    }

private fun ToolCallUi.isSuccessfulCreate(): Boolean =
    tool == ARTIFACT_CREATE_TOOL && status == ToolStatus.Succeeded
