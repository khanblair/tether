package app.tether.home

import app.tether.core.generated.SessionStatusView
import app.tether.design.components.SessionState
import app.tether.git.GitFailure
import app.tether.git.GitFailureException
import app.tether.git.GitGateway
import app.tether.session.SessionGateway
import app.tether.session.SessionInfo

/**
 * Maps a core session status to the state the lists show. Running covers every turn step, and
 * Waiting covers approval and pause. Interrupted counts as Failed, so Needs attention lists it.
 */
internal fun SessionStatusView.toSessionState(): SessionState =
    when (this) {
        SessionStatusView.IDLE -> SessionState.Idle
        SessionStatusView.REQUESTING,
        SessionStatusView.STREAMING,
        SessionStatusView.CHECKING_TOOL,
        SessionStatusView.RUNNING_TOOL,
        -> SessionState.Running
        SessionStatusView.AWAITING_APPROVAL,
        SessionStatusView.PAUSED,
        -> SessionState.Waiting
        SessionStatusView.INTERRUPTED,
        SessionStatusView.FAILED,
        -> SessionState.Failed
    }

/**
 * The projects from the core. Git and executor reads happen with the other source reads, off the
 * main thread in the view model. A missing repository is distinct from a failed Git read.
 */
class CoreProjectsSource(
    private val projects: ProjectGateway,
    private val sessions: SessionGateway,
    private val git: GitGateway? = null,
    private val executors: ProjectExecutorSource? = null,
) : ProjectsSource {
    override fun projects(): List<ProjectSummary> =
        projects.list().map { project ->
            val gitFacts = git?.facts(project.id) ?: GitFacts()
            ProjectSummary(
                id = project.id,
                name = project.name,
                branch = gitFacts.branch,
                uncommitted = gitFacts.uncommitted,
                lastActivityAt = project.lastActivityMs,
                running =
                    sessions.listSessions(project.id).any {
                        it.status.toSessionState() == SessionState.Running
                    },
                executor =
                    executors?.let { source ->
                        runCatching { source.executor(project.id) }.getOrNull()
                    },
                hasRepository = gitFacts.hasRepository,
            )
        }

    private fun GitGateway.facts(projectId: String): GitFacts {
        var hasRepository = true
        val branch =
            try {
                currentBranch(projectId).orEmpty()
            } catch (failure: GitFailureException) {
                if (failure.failure == GitFailure.NotRepository) hasRepository = false
                ""
            } catch (_: RuntimeException) {
                ""
            }
        val uncommitted =
            try {
                status(projectId).size
            } catch (failure: GitFailureException) {
                if (failure.failure == GitFailure.NotRepository) hasRepository = false
                -1
            } catch (_: RuntimeException) {
                -1
            }
        return GitFacts(branch, uncommitted, hasRepository)
    }
}

private data class GitFacts(
    val branch: String = "",
    val uncommitted: Int = 0,
    val hasRepository: Boolean = true,
)

/**
 * The sessions of every project, then the chats, from the core, each with its own last change
 * time. Sessions keep the core's order within a project. A chat shows [chatLabel] where a project
 * name goes.
 */
class CoreSessionsSource(
    private val projects: ProjectGateway,
    private val sessions: SessionGateway,
    /** The name a chat shows where a project name goes. */
    private val chatLabel: String = "Chat",
) : SessionsSource {
    override fun sessions(): List<SessionSummary> =
        projects.list().flatMap { project ->
            sessions.listSessions(project.id).map { it.toSummary(project) }
        } + sessions.listChatSessions().map { it.toChatSummary() }

    override fun archivedSessions(): List<SessionSummary> =
        projects.list().flatMap { project ->
            sessions.listArchived(project.id).map { it.toSummary(project) }
        } + sessions.listArchivedChats().map { it.toChatSummary() }

    private fun SessionInfo.toChatSummary(): SessionSummary =
        SessionSummary(
            id = id,
            title = title,
            projectName = chatLabel,
            state = status.toSessionState(),
            updatedAt = updatedAtMs,
            projectId = null,
            pinned = pinned,
            isChat = true,
        )

    private fun SessionInfo.toSummary(project: ProjectInfo): SessionSummary =
        SessionSummary(
            id = id,
            title = title,
            projectName = project.name,
            state = status.toSessionState(),
            updatedAt = updatedAtMs,
            projectId = project.id,
            pinned = pinned,
        )
}
