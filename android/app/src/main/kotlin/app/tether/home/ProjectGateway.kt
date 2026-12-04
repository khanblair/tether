package app.tether.home

import app.tether.core.generated.ProjectRuntime
import app.tether.core.generated.ProjectRuntimeException
import app.tether.core.generated.ProjectSkillTrustView
import app.tether.core.generated.ProjectView

/** A saved project as the app's screens use it. Times are epoch milliseconds. */
data class ProjectInfo(
    val id: String,
    val name: String,
    val lastActivityMs: Long,
)

/** Project skill presence and the current trust decision. */
data class ProjectSkillTrust(
    val hasProjectSkills: Boolean,
    val trusted: Boolean,
    val skillNames: List<String>,
)

/** The result of creating a project. */
sealed interface CreateProjectResult {
    /** The project now exists and survives a restart. */
    data class Created(
        val project: ProjectInfo,
    ) : CreateProjectResult

    /** The core rejected the name. */
    data object InvalidName : CreateProjectResult

    /** The project folder or the database could not be used. Nothing was created. */
    data object Unavailable : CreateProjectResult
}

/**
 * What the project screens need from the Rust core. Every call blocks, so callers run it off the
 * main thread. A fake implements this in unit tests, so no test loads the native library.
 */
interface ProjectTrustSource {
    /** Reads whether project skills exist and whether this project is trusted. */
    fun projectSkillTrust(id: String): ProjectSkillTrust

    /** Trusts the project configuration and its skills. */
    fun trustProject(id: String)

    /** Revokes project configuration and skill trust. */
    fun untrustProject(id: String)
}

/** A source for saved projects and their trust state. */
interface ProjectGateway : ProjectTrustSource {
    /** Every saved project, in the core's order. */
    fun list(): List<ProjectInfo>

    /** Creates a project named [name]. The core trims the name and checks it again. */
    fun create(name: String): CreateProjectResult

    /** The project with [id], or null when none is saved under that id. */
    fun load(id: String): ProjectInfo?
}

/**
 * The real gateway: forwards each call to the UniFFI [ProjectRuntime]. The runtime is created on
 * the first call, which runs off the main thread, so opening the database never blocks the UI.
 */
class CoreProjectGateway(
    lazyRuntime: Lazy<ProjectRuntime>,
) : ProjectGateway {
    private val runtime: ProjectRuntime by lazyRuntime

    override fun list(): List<ProjectInfo> = runtime.listProjects().map(ProjectView::toInfo)

    override fun create(name: String): CreateProjectResult =
        try {
            CreateProjectResult.Created(runtime.createProject(name).toInfo())
        } catch (_: ProjectRuntimeException.InvalidName) {
            CreateProjectResult.InvalidName
        } catch (_: ProjectRuntimeException.Unavailable) {
            CreateProjectResult.Unavailable
        }

    override fun load(id: String): ProjectInfo? =
        try {
            runtime.loadProject(id).toInfo()
        } catch (_: ProjectRuntimeException.NotFound) {
            null
        }

    override fun projectSkillTrust(id: String): ProjectSkillTrust =
        try {
            runtime.projectSkillTrust(id).toProjectSkillTrust()
        } catch (failure: ProjectRuntimeException) {
            throw ProjectTrustFailure(failure)
        }

    override fun trustProject(id: String) {
        try {
            runtime.trustProject(id)
        } catch (failure: ProjectRuntimeException) {
            throw ProjectTrustFailure(failure)
        }
    }

    override fun untrustProject(id: String) {
        try {
            runtime.untrustProject(id)
        } catch (failure: ProjectRuntimeException) {
            throw ProjectTrustFailure(failure)
        }
    }
}

/** A project trust call failed without exposing core text to the UI or logs. */
class ProjectTrustFailure(
    cause: Throwable,
) : Exception(cause)

private fun ProjectSkillTrustView.toProjectSkillTrust(): ProjectSkillTrust =
    ProjectSkillTrust(
        hasProjectSkills = hasProjectSkills,
        trusted = trusted,
        skillNames = skillNames,
    )

private fun ProjectView.toInfo(): ProjectInfo =
    ProjectInfo(id = id, name = name, lastActivityMs = lastActivityMs)
