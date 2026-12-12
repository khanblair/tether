package app.tether.schedules

import app.tether.R
import app.tether.session.ModelGroup

/** A daily or weekly local recurrence, evaluated in [ScheduleDraft.timeZoneId]. */
data class ScheduleRecurrence(
    val frequency: ScheduleFrequency,
    val hour: Int,
    val minute: Int,
    val dayOfWeek: Int? = null,
)

enum class ScheduleFrequency { Daily, Weekly }

/** The editable definition. New tasks are saved disabled until the owner enables them. */
data class ScheduleDraft(
    val title: String,
    val prompt: String,
    val projectId: String,
    val provider: String,
    val modelId: String,
    val recurrence: ScheduleRecurrence,
    val timeZoneId: String,
    val requiresNetwork: Boolean,
    val permissionMode: SchedulePermission,
    val maxSpendMinor: Long?,
    val templateId: String? = null,
)

enum class SchedulePermission { Ask, AcceptEdits, Plan, Bypass }

internal fun SchedulePermission.labelRes(): Int =
    when (this) {
        SchedulePermission.Ask -> R.string.schedules_permission_ask
        SchedulePermission.AcceptEdits -> R.string.schedules_permission_accept
        SchedulePermission.Plan -> R.string.schedules_permission_plan
        SchedulePermission.Bypass -> R.string.schedules_permission_bypass
    }

/** The line under a mode that needs one: Bypass says what an unattended run may do. */
internal fun SchedulePermission.descriptionRes(): Int? =
    when (this) {
        SchedulePermission.Bypass -> R.string.schedules_permission_bypass_body
        else -> null
    }

enum class ScheduleRequirement { Project, ProviderKey, Model, GitHub, Ci }

class MissingScheduleRequirement(
    val requirement: ScheduleRequirement,
) : IllegalStateException()

/** True when the task editor can supply what is missing, so the banner opens it. */
internal fun ScheduleRequirement.fixedInEditor(): Boolean =
    this == ScheduleRequirement.Project || this == ScheduleRequirement.Model

internal fun ScheduleRequirement.messageRes(): Int =
    when (this) {
        ScheduleRequirement.Project -> R.string.schedules_missing_project
        ScheduleRequirement.ProviderKey -> R.string.schedules_missing_provider
        ScheduleRequirement.Model -> R.string.schedules_missing_model
        ScheduleRequirement.GitHub -> R.string.schedules_missing_github
        ScheduleRequirement.Ci -> R.string.schedules_missing_ci
    }

enum class ScheduleRunStatus {
    Queued,
    Running,
    WaitingApproval,
    Blocked,
    Delayed,
    Failed,
    Completed,
    Stopped,
    Missed,
}

/** One durable task and its most recent execution summary. */
data class ScheduleTask(
    val id: String,
    val draft: ScheduleDraft,
    val enabled: Boolean,
    val nextRunAtMillis: Long?,
    val lastRunAtMillis: Long?,
    val lastStatus: ScheduleRunStatus?,
    val runningRunId: String?,
)

/** A durable attempt. [reason] is a safe user-facing explanation, never a secret or prompt body. */
data class ScheduleRun(
    val id: String,
    val taskId: String,
    val status: ScheduleRunStatus,
    val scheduledAtMillis: Long,
    val startedAtMillis: Long?,
    val finishedAtMillis: Long?,
    val reason: String?,
    val sessionId: String?,
)

/** Template copies are local disabled drafts. They never turn on from a gallery tap. */
data class ScheduleTemplate(
    val id: String,
    val version: Int,
    val title: String,
    val description: String,
    val requiredCapability: String,
)

data class ScheduleProjectChoice(
    val id: String,
    val name: String,
)

/** Blocking core and Android scheduler work stays behind this suspend interface. */
interface ScheduleGateway {
    suspend fun list(): List<ScheduleTask>

    suspend fun get(id: String): ScheduleTask

    suspend fun create(draft: ScheduleDraft): ScheduleTask

    suspend fun update(
        id: String,
        draft: ScheduleDraft,
    ): ScheduleTask

    suspend fun delete(id: String)

    suspend fun setEnabled(
        id: String,
        enabled: Boolean,
    ): ScheduleTask

    suspend fun runNow(id: String): ScheduleRun

    suspend fun stop(id: String)

    suspend fun history(id: String): List<ScheduleRun>

    suspend fun templates(): List<ScheduleTemplate>

    suspend fun createFromTemplate(templateId: String): ScheduleTask

    suspend fun projects(): List<ScheduleProjectChoice>

    /** Models of each provider with a saved key, grouped as the shared model sheet reads them. */
    suspend fun models(): List<ModelGroup>
}
