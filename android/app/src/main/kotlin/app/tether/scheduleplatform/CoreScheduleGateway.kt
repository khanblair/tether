package app.tether.scheduleplatform

import app.tether.core.generated.ProviderView
import app.tether.core.generated.ScheduleDraftView
import app.tether.core.generated.ScheduleRunView
import app.tether.core.generated.ScheduleRuntime
import app.tether.core.generated.ScheduleTaskView
import app.tether.core.generated.SessionStatusView
import app.tether.schedules.MissingScheduleRequirement
import app.tether.schedules.ScheduleDraft
import app.tether.schedules.ScheduleFrequency
import app.tether.schedules.ScheduleGateway
import app.tether.schedules.SchedulePermission
import app.tether.schedules.ScheduleProjectChoice
import app.tether.schedules.ScheduleRecurrence
import app.tether.schedules.ScheduleRequirement
import app.tether.schedules.ScheduleRun
import app.tether.schedules.ScheduleRunStatus
import app.tether.schedules.ScheduleTask
import app.tether.schedules.ScheduleTemplate
import app.tether.schedules.firstRunnable
import app.tether.schedules.withModel
import app.tether.session.ModelGroup
import app.tether.settings.executors.CiReadiness
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Rust scheduler plus Android alarm registration behind the screen's suspend gateway. */
class CoreScheduleGateway(
    private val platform: SchedulePlatform,
    deps: ScheduleDependencies,
) : ScheduleGateway {
    private val projects = deps.projects
    private val providers = deps.providers
    private val sessions = deps.sessions
    private val sessionHistory = deps.sessionHistory
    private val github = deps.github
    private val executors = deps.executors
    internal val runtime by lazy { ScheduleRuntime(platform.root) }
    private val alarms = platform.alarms

    override suspend fun list(): List<ScheduleTask> =
        io {
            reconcileApprovalRuns(runtime.list())
            runtime.list().map(ScheduleTaskView::toTask)
        }

    override suspend fun get(id: String): ScheduleTask =
        io {
            reconcileApprovalRuns(listOf(runtime.get(id)))
            runtime.get(id).toTask()
        }

    override suspend fun create(draft: ScheduleDraft): ScheduleTask =
        io {
            runtime.create(draft.toView()).toTask()
        }

    override suspend fun update(
        id: String,
        draft: ScheduleDraft,
    ): ScheduleTask =
        io {
            runtime.update(id, draft.toView(), now()).toTask().also(alarms::update)
        }

    override suspend fun delete(id: String): Unit =
        io {
            runtime.delete(id)
            alarms.cancel(id)
        }

    override suspend fun setEnabled(
        id: String,
        enabled: Boolean,
    ): ScheduleTask =
        io {
            if (enabled) checkReady(runtime.get(id).toTask())
            runtime.setEnabled(id, enabled, now()).toTask().also(alarms::update)
        }

    override suspend fun runNow(id: String): ScheduleRun =
        io {
            checkReady(runtime.get(id).toTask())
            val run = runtime.runNow(id, now()).toRun()
            if (ScheduleRunService.start(platform.context, id, run.id)) {
                run
            } else {
                runtime
                    .finishRun(
                        run.id,
                        "blocked",
                        "Android could not start the scheduled run",
                        null,
                        now(),
                    ).toRun()
            }
        }

    override suspend fun stop(id: String): Unit =
        io {
            runtime.stop(id, now())
            ScheduleRunService.stop(platform.context, id)
        }

    override suspend fun history(id: String): List<ScheduleRun> =
        io {
            reconcileApprovalRuns(listOf(runtime.get(id)))
            runtime.history(id).map(ScheduleRunView::toRun)
        }

    override suspend fun templates(): List<ScheduleTemplate> =
        io {
            runtime.templates().map { template ->
                ScheduleTemplate(
                    template.id,
                    template.version.toInt(),
                    template.title,
                    template.description,
                    template.requiredCapability,
                )
            }
        }

    override suspend fun createFromTemplate(templateId: String): ScheduleTask =
        io {
            withFirstModel(runtime.createFromTemplate(templateId).toTask())
        }

    override suspend fun projects(): List<ScheduleProjectChoice> =
        io {
            projects.list().map { ScheduleProjectChoice(it.id, it.name) }
        }

    override suspend fun models(): List<ModelGroup> = io { modelGroups() }

    private fun modelGroups(): List<ModelGroup> =
        ProviderView.entries
            .filter(providers::hasKey)
            .map { ModelGroup(it, sessions.models(it)) }
            .filter { it.models.isNotEmpty() }

    /**
     * A template copy starts with no model. Fills in the first one that can run agents so the task
     * needs only a project. With no usable model the task stays as it was.
     */
    private fun withFirstModel(task: ScheduleTask): ScheduleTask {
        val model = runCatching { modelGroups().firstRunnable() }.getOrNull() ?: return task
        return runtime
            .update(task.id, task.draft.withModel(model).toView(), now())
            .toTask()
    }

    /** Recovers interrupted runs and registers enabled tasks after process start. */
    suspend fun restore() =
        io {
            runtime.recoverInterrupted(now())
            reconcileApprovalRuns(runtime.list())
            hideRunSessions(runtime.list())
            alarms.sync(runtime.list().map(ScheduleTaskView::toTask))
        }

    /** Re-registers enabled tasks when the system clock or time zone changes. */
    suspend fun rescheduleAll() = io { alarms.sync(runtime.list().map(ScheduleTaskView::toTask)) }

    private fun now(): Long = platform.clock()

    /**
     * Leaves the sessions of earlier runs out of the lists. Runs from before scheduled sessions
     * were hidden made normal sessions, and this is safe to repeat for the ones already hidden.
     */
    private fun hideRunSessions(tasks: List<ScheduleTaskView>) {
        val ids = tasks.flatMap { task -> runtime.history(task.id).mapNotNull { it.sessionId } }
        runCatching { sessionHistory.hideScheduledSessions(ids.distinct()) }
    }

    private fun reconcileApprovalRuns(tasks: List<ScheduleTaskView>) {
        tasks.forEach { task ->
            val runId = task.runningRunId ?: return@forEach
            val run = runtime.history(task.id).firstOrNull { it.id == runId } ?: return@forEach
            if (run.status != "waiting_approval") return@forEach
            val sessionId = run.sessionId ?: return@forEach
            val status =
                runCatching { sessionHistory.sessionStatus(sessionId) }.getOrNull()
                    ?: return@forEach
            val terminal = approvalRunOutcome(status) ?: return@forEach
            runCatching { runtime.finishRun(runId, terminal, null, sessionId, now()) }
        }
    }

    /** Throws the first missing requirement, in the order the editor reports them. */
    private fun checkReady(task: ScheduleTask) {
        val missing =
            projectRequirement(task.draft)
                ?: providerRequirement(task.draft)
                ?: capabilityRequirement(task.draft)
        if (missing != null) throw MissingScheduleRequirement(missing)
    }

    private fun projectRequirement(draft: ScheduleDraft): ScheduleRequirement? =
        if (projectMissing(draft.projectId, draft.templateId) { projectExists(draft.projectId) }) {
            ScheduleRequirement.Project
        } else {
            null
        }

    private fun projectExists(id: String): Boolean = projects.list().any { it.id == id }

    private fun providerRequirement(draft: ScheduleDraft): ScheduleRequirement? {
        val provider =
            ProviderView.entries.firstOrNull { it.name == draft.provider }
                ?: return ScheduleRequirement.ProviderKey
        return when {
            !providers.hasKey(provider) -> ScheduleRequirement.ProviderKey
            sessions.models(provider).none { it.id == draft.modelId && it.tools != false } ->
                ScheduleRequirement.Model
            else -> null
        }
    }

    private fun capabilityRequirement(draft: ScheduleDraft): ScheduleRequirement? {
        val capability = requiredCapability(runtime, draft.templateId)
        return when {
            capability.contains("GitHub") &&
                !runCatching { github.status().signedIn }.getOrDefault(false) ->
                ScheduleRequirement.GitHub
            capability.contains("CI") &&
                runCatching { executors.ciReadiness(draft.projectId) }.getOrNull() !=
                CiReadiness.Ready ->
                ScheduleRequirement.Ci
            else -> null
        }
    }

    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
}

/**
 * The final run status for a run that waited for approval, once its session has moved on. Null
 * means the session is still waiting, so the run stays open.
 */
internal fun approvalRunOutcome(status: SessionStatusView): String? =
    when (status) {
        SessionStatusView.IDLE -> "completed"
        SessionStatusView.FAILED -> "failed"
        SessionStatusView.INTERRUPTED -> "stopped"
        else -> null
    }

/**
 * True when the task names a project that is gone, or is from a template and names none. A task
 * the user wrote may have no project at all: it runs as a chat.
 */
internal fun projectMissing(
    projectId: String,
    templateId: String?,
    exists: () -> Boolean,
): Boolean = if (projectId.isBlank()) templateId != null else !exists()

/** The capability a template needs, or an empty string when the task has no template. */
internal fun requiredCapability(
    runtime: ScheduleRuntime,
    templateId: String?,
): String =
    templateId
        ?.let { id ->
            runtime.templates().firstOrNull { it.id == id }?.requiredCapability
        }.orEmpty()

internal fun ScheduleDraft.toView(): ScheduleDraftView =
    ScheduleDraftView(
        templateId = templateId,
        title = title,
        prompt = prompt,
        projectId = projectId,
        provider = provider,
        modelId = modelId,
        frequency = recurrence.frequency.name.lowercase(),
        hour = recurrence.hour.toUByte(),
        minute = recurrence.minute.toUByte(),
        dayOfWeek = recurrence.dayOfWeek?.toUByte(),
        timeZoneId = timeZoneId,
        requiresNetwork = requiresNetwork,
        permissionMode = permissionMode.name.lowercase(),
        maxSpendMinor = maxSpendMinor?.toULong(),
    )

internal fun ScheduleDraftView.toDraft(): ScheduleDraft =
    ScheduleDraft(
        templateId = templateId,
        title = title,
        prompt = prompt,
        projectId = projectId,
        provider = provider,
        modelId = modelId,
        recurrence =
            ScheduleRecurrence(
                frequency =
                    if (frequency ==
                        "weekly"
                    ) {
                        ScheduleFrequency.Weekly
                    } else {
                        ScheduleFrequency.Daily
                    },
                hour = hour.toInt(),
                minute = minute.toInt(),
                dayOfWeek = dayOfWeek?.toInt(),
            ),
        timeZoneId = timeZoneId,
        requiresNetwork = requiresNetwork,
        permissionMode =
            when (permissionMode) {
                "plan" -> SchedulePermission.Plan
                "accept_edits" -> SchedulePermission.AcceptEdits
                "bypass" -> SchedulePermission.Bypass
                else -> SchedulePermission.Ask
            },
        maxSpendMinor = maxSpendMinor?.toLong(),
    )

private fun ScheduleTaskView.toTask(): ScheduleTask =
    ScheduleTask(
        id = id,
        draft = draft.toDraft(),
        enabled = enabled,
        nextRunAtMillis = nextRunAtMs,
        lastRunAtMillis = lastRunAtMs,
        lastStatus = lastStatus?.toStatus(),
        runningRunId = runningRunId,
    )

private fun ScheduleRunView.toRun(): ScheduleRun =
    ScheduleRun(
        id = id,
        taskId = taskId,
        status = status.toStatus(),
        scheduledAtMillis = scheduledAtMs,
        startedAtMillis = startedAtMs,
        finishedAtMillis = finishedAtMs,
        reason = reason,
        sessionId = sessionId,
    )

internal fun String.toStatus(): ScheduleRunStatus =
    when (this) {
        "queued" -> ScheduleRunStatus.Queued
        "running" -> ScheduleRunStatus.Running
        "waiting_approval" -> ScheduleRunStatus.WaitingApproval
        "blocked" -> ScheduleRunStatus.Blocked
        "delayed" -> ScheduleRunStatus.Delayed
        "failed" -> ScheduleRunStatus.Failed
        "completed" -> ScheduleRunStatus.Completed
        "stopped" -> ScheduleRunStatus.Stopped
        "missed" -> ScheduleRunStatus.Missed
        else -> error("Unknown scheduled run status")
    }
