package app.tether.session.loads

import app.tether.core.generated.NewSessionPreviewView
import app.tether.core.generated.SessionRuntime
import app.tether.session.SessionInfo

/** The context a session in one project loads when its first turn starts. */
data class SessionLoads(
    val instructionsFile: String?,
    val instructionsLines: Int,
    val memoryEntries: Int,
    val skillsAvailable: Int,
    val lastSessionTitle: String?,
    val lastSessionUpdatedAtMs: Long?,
)

/**
 * These loads with the last session taken from [sessions], leaving out the session with
 * [excludedId]. The core names the newest session of the project, which is the empty one the
 * person just opened, so a session screen asks for the one before it. A session with no title is
 * skipped, and the last session is null when no other session is left.
 */
fun SessionLoads.withLastSessionExcluding(
    sessions: List<SessionInfo>,
    excludedId: String,
): SessionLoads {
    val last =
        sessions
            .filter { it.id != excludedId && it.title.isNotBlank() }
            .maxWithOrNull(compareBy<SessionInfo>({ it.updatedAtMs }, { it.id }))
    return copy(lastSessionTitle = last?.title, lastSessionUpdatedAtMs = last?.updatedAtMs)
}

/** Reads what a project loads into a session. Calls block, so run them off the main thread. */
interface SessionLoadsGateway {
    /** Reads the context that a session in [projectId] loads. */
    fun loads(projectId: String): SessionLoads

    /** Reads the context a chat loads: memory and skills, with no instructions file. */
    fun chatLoads(): SessionLoads
}

/** The real gateway over the lazy UniFFI session runtime. */
class CoreSessionLoadsGateway(
    lazyRuntime: Lazy<SessionRuntime>,
) : SessionLoadsGateway {
    private val runtime: SessionRuntime by lazyRuntime

    override fun loads(projectId: String): SessionLoads =
        runtime.newSessionPreview(projectId).toLoads()

    override fun chatLoads(): SessionLoads = runtime.chatSessionPreview().toLoads()
}

private fun NewSessionPreviewView.toLoads(): SessionLoads =
    SessionLoads(
        instructionsFile = instructionsFile,
        instructionsLines = instructionsLines.toInt(),
        memoryEntries = memoryEntries.toInt(),
        skillsAvailable = skillsAvailable.toInt(),
        lastSessionTitle = lastSessionTitle,
        lastSessionUpdatedAtMs = lastSessionUpdatedAtMs,
    )
