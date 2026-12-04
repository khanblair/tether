package app.tether.settings.executors

import app.tether.core.generated.CiRunView
import app.tether.core.generated.CiRuntime
import app.tether.core.generated.CiRuntimeException
import app.tether.core.generated.ExecutorProgress
import app.tether.core.generated.ExecutorRuntimeException
import app.tether.core.generated.ProjectRuntime
import app.tether.core.generated.SessionRuntime
import java.io.File

/**
 * The real gateway over the UniFFI [SessionRuntime] (executor calls) and [CiRuntime] (CI calls).
 * Every call blocks and maps the core's errors to [ExecutorsCallFailed].
 */
class CoreExecutorsGateway(
    private val sessionRuntime: Lazy<SessionRuntime>,
    private val ciRuntime: Lazy<CiRuntime>,
    private val workflowWriter: WorkflowWriter? = null,
) : ExecutorsGateway {
    override fun linuxReady(): Boolean =
        guardExecutors { sessionRuntime.value.executorAvailability().linuxReady }

    override fun runtimePacks(): List<PackSummary> =
        guardExecutors {
            sessionRuntime.value.runtimePacks().map { pack ->
                PackSummary(
                    id = pack.id,
                    version = pack.version,
                    installed = pack.installed,
                    sizeBytes = pack.sizeBytes.toLong(),
                )
            }
        }

    override fun installPack(
        packId: String,
        manifestUrl: String,
        report: ProgressReport,
    ) {
        guardExecutors {
            sessionRuntime.value.installRuntimePack(packId, manifestUrl, report.toCore())
        }
    }

    override fun setupLinux(
        manifestUrl: String,
        report: ProgressReport,
    ) {
        guardExecutors { sessionRuntime.value.setupLinuxMode(manifestUrl, report.toCore()) }
    }

    override fun projectNetwork(projectId: String): Boolean =
        guardExecutors { sessionRuntime.value.projectNetwork(projectId) }

    override fun setProjectNetwork(
        projectId: String,
        allowed: Boolean,
    ) {
        guardExecutors { sessionRuntime.value.setProjectNetwork(projectId, allowed) }
    }

    override fun ciReadiness(projectId: String): CiReadiness =
        guardCi {
            ciRuntime.value.ciStatus(projectId).let { status ->
                ciReadinessOf(
                    ready = status.ready,
                    workflowPresent = status.workflowPresent,
                    workflowCurrent = status.workflowCurrent,
                    reason = status.reason,
                )
            }
        }

    override fun ciRuns(
        projectId: String,
        limit: Int,
    ): List<CiRunSummary> =
        guardCi {
            ciRuntime.value.listCiRuns(projectId, limit.toUInt()).map { it.toSummary() }
        }

    override fun workflowProposal(projectId: String): WorkflowProposal? =
        guardCi { ciRuntime.value.workflowProposal(projectId)?.toProposal() }

    override fun addWorkflow(
        projectId: String,
        proposal: WorkflowProposal,
    ) {
        workflowWriter?.write(projectId, proposal)
            ?: throw ExecutorsCallFailed(ExecutorsFailure.NotConfigured)
    }

    /** The core's error message can hold the GitHub detail, so it is never kept or shown. */
    @Suppress("SwallowedException")
    private inline fun <T> guardExecutors(block: () -> T): T =
        try {
            block()
        } catch (error: ExecutorRuntimeException) {
            throw ExecutorsCallFailed(error.toFailure(), error.detail())
        }

    /** The core's error message can hold the GitHub detail, so it is never kept or shown. */
    @Suppress("SwallowedException")
    private inline fun <T> guardCi(block: () -> T): T =
        try {
            block()
        } catch (error: CiRuntimeException) {
            throw ExecutorsCallFailed(error.toFailure())
        }
}

/** The one approval-equivalent write used by the CI setup screen. */
fun interface WorkflowWriter {
    fun write(
        projectId: String,
        proposal: WorkflowProposal,
    )
}

/** Writes only the core-approved workflow path inside the project's guarded workspace. */
class WorkspaceWorkflowWriter(
    private val projectRuntime: Lazy<ProjectRuntime>,
    private val workspacesRoot: String,
) : WorkflowWriter {
    override fun write(
        projectId: String,
        proposal: WorkflowProposal,
    ) {
        if (proposal.path != WORKFLOW_PATH) {
            throw ExecutorsCallFailed(ExecutorsFailure.Unknown)
        }
        val project =
            runCatching { projectRuntime.value.loadProject(projectId) }
                .getOrElse { throw ExecutorsCallFailed(ExecutorsFailure.ProjectNotFound) }
        val workspace = File(project.root ?: workspacesRoot, project.path).canonicalFile
        val target = File(workspace, proposal.path).canonicalFile
        if (!target.path.startsWith("${workspace.path}${File.separator}")) {
            throw ExecutorsCallFailed(ExecutorsFailure.Unknown)
        }
        if (target.exists()) {
            throw ExecutorsCallFailed(ExecutorsFailure.Unknown)
        }
        runCatching {
            target.parentFile?.mkdirs()
            target.writeText(proposal.content)
        }.getOrElse { throw ExecutorsCallFailed(ExecutorsFailure.Unavailable) }
    }

    private companion object {
        const val WORKFLOW_PATH = ".github/workflows/tether.yml"
    }
}

/** Passes byte progress from the core to a plain [ProgressReport], without UniFFI types. */
private fun ProgressReport.toCore(): ExecutorProgress {
    val report = this
    return object : ExecutorProgress {
        override fun onProgress(
            downloaded: ULong,
            total: ULong,
        ) {
            report(downloaded.toLong(), total.toLong())
        }
    }
}

private fun CiRunView.toSummary(): CiRunSummary =
    CiRunSummary(
        id = id.toLong(),
        title = title,
        branch = branch,
        status = status,
        conclusion = conclusion,
        startedAt = startedAt,
        durationSeconds = durationSeconds.toLong(),
        htmlUrl = htmlUrl,
    )

private fun app.tether.core.generated.WorkflowProposalView.toProposal(): WorkflowProposal =
    WorkflowProposal(path = path, content = content, diff = diff, isNew = isNew)
