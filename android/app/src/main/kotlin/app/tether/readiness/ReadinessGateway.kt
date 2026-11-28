package app.tether.readiness

import app.tether.core.generated.EnvironmentIssueKindView
import app.tether.core.generated.EnvironmentIssueView
import app.tether.core.generated.EnvironmentReportView
import app.tether.core.generated.LinuxStateView
import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SessionRuntimeException

/** The Linux mode states the readiness screen can show. */
enum class LinuxReadiness {
    NotSetUp,
    Ready,
    NeedsRepair,
}

/** The issue categories shown by the readiness screen. */
enum class ReadinessIssueKind {
    LinuxNotSetUp,
    LinuxNeedsRepair,
    NetworkOff,
    GithubSignedOut,
    IdentityNotSet,
    NoRepository,
    WorkspaceUnavailable,
}

/** One actionable readiness issue, without exposing generated binding types to the UI. */
data class ReadinessIssue(
    val kind: ReadinessIssueKind,
    val text: String,
    val fix: String,
)

/** The live agent capabilities for one project. */
data class ReadinessReport(
    val projectName: String,
    val workspaceOpen: Boolean,
    val sandboxPrograms: List<String>,
    val linux: LinuxReadiness,
    val linuxNetwork: Boolean?,
    val repository: Boolean,
    val branch: String?,
    val remote: String?,
    val githubUser: String?,
    val identitySet: Boolean,
    val mode: String,
    val skills: Int,
    val issues: List<ReadinessIssue>,
)

/** Fixed failure categories for a readiness read. */
enum class ReadinessFailure {
    ProjectNotFound,
    Unavailable,
    Unknown,
}

/** Thrown when the readiness report cannot be read. */
class ReadinessCallFailed(
    val failure: ReadinessFailure,
    cause: Throwable? = null,
) : Exception(failure.name, cause)

/** A blocking source for a readiness report. Callers run it off the main thread. */
interface ReadinessGateway {
    /** Reads the live readiness report for [projectId]. */
    fun report(projectId: String): ReadinessReport
}

/** The real readiness source over the app's shared lazy session runtime. */
class CoreReadinessGateway(
    private val runtime: Lazy<SessionRuntime>,
) : ReadinessGateway {
    override fun report(projectId: String): ReadinessReport =
        try {
            runtime.value.environmentReport(projectId).toReadinessReport()
        } catch (error: SessionRuntimeException.NotFound) {
            throw ReadinessCallFailed(ReadinessFailure.ProjectNotFound, error)
        } catch (error: SessionRuntimeException) {
            throw ReadinessCallFailed(ReadinessFailure.Unavailable, error)
        }
}

private fun EnvironmentReportView.toReadinessReport(): ReadinessReport =
    ReadinessReport(
        projectName = projectName,
        workspaceOpen = workspaceOpen,
        sandboxPrograms = sandboxPrograms,
        linux = linux.toLinuxReadiness(),
        linuxNetwork = linuxNetwork,
        repository = repository,
        branch = branch,
        remote = remote,
        githubUser = githubUser,
        identitySet = identitySet,
        mode = mode,
        skills = skills.toInt(),
        issues = issues.map(EnvironmentIssueView::toReadinessIssue),
    )

private fun LinuxStateView.toLinuxReadiness(): LinuxReadiness =
    when (this) {
        LinuxStateView.NOT_SET_UP -> LinuxReadiness.NotSetUp
        LinuxStateView.READY -> LinuxReadiness.Ready
        LinuxStateView.NEEDS_REPAIR -> LinuxReadiness.NeedsRepair
    }

private fun EnvironmentIssueView.toReadinessIssue(): ReadinessIssue =
    ReadinessIssue(
        kind = kind.toReadinessIssueKind(),
        text = text,
        fix = fix,
    )

private fun EnvironmentIssueKindView.toReadinessIssueKind(): ReadinessIssueKind =
    when (this) {
        EnvironmentIssueKindView.LINUX_NOT_SET_UP -> ReadinessIssueKind.LinuxNotSetUp
        EnvironmentIssueKindView.LINUX_NEEDS_REPAIR -> ReadinessIssueKind.LinuxNeedsRepair
        EnvironmentIssueKindView.NETWORK_OFF -> ReadinessIssueKind.NetworkOff
        EnvironmentIssueKindView.GIT_HUB_SIGNED_OUT -> ReadinessIssueKind.GithubSignedOut
        EnvironmentIssueKindView.IDENTITY_NOT_SET -> ReadinessIssueKind.IdentityNotSet
        EnvironmentIssueKindView.NO_REPOSITORY -> ReadinessIssueKind.NoRepository
        EnvironmentIssueKindView.WORKSPACE_UNAVAILABLE -> ReadinessIssueKind.WorkspaceUnavailable
    }
