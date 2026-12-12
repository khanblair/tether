package app.tether.schedules

import app.tether.session.ModelGroup

/**
 * A schedule gateway in memory for the view model tests. Set the data before the call. Set
 * [failure] to make the next calls throw. Every call is counted by name in [calls].
 */
class FakeScheduleGateway(
    var tasks: List<ScheduleTask> = emptyList(),
    var templates: List<ScheduleTemplate> = emptyList(),
    var projects: List<ScheduleProjectChoice> = emptyList(),
    var models: List<ModelGroup> = emptyList(),
    var history: List<ScheduleRun> = emptyList(),
    var templateTask: ScheduleTask = scheduleTask("from-template", enabled = false),
    var failure: Exception? = null,
) : ScheduleGateway {
    /** The names of the calls made, in order. */
    val calls = mutableListOf<String>()

    /** The draft of the last [create] call. */
    var created: ScheduleDraft? = null

    /** The draft of the last [update] call. */
    var updated: ScheduleDraft? = null

    private fun <T> record(
        name: String,
        value: () -> T,
    ): T {
        calls += name
        failure?.let { throw it }
        return value()
    }

    override suspend fun list(): List<ScheduleTask> = record("list") { tasks }

    override suspend fun get(id: String): ScheduleTask =
        record("get:$id") { tasks.first { it.id == id } }

    override suspend fun create(draft: ScheduleDraft): ScheduleTask =
        record("create") {
            created = draft
            scheduleTask("new-task", title = draft.title, enabled = false)
        }

    override suspend fun update(
        id: String,
        draft: ScheduleDraft,
    ): ScheduleTask =
        record("update:$id") {
            updated = draft
            scheduleTask(id, title = draft.title)
        }

    override suspend fun delete(id: String) {
        record("delete:$id") {}
    }

    override suspend fun setEnabled(
        id: String,
        enabled: Boolean,
    ): ScheduleTask =
        record("setEnabled:$id") {
            tasks = tasks.map { if (it.id == id) it.copy(enabled = enabled) else it }
            tasks.first { it.id == id }
        }

    override suspend fun runNow(id: String): ScheduleRun =
        record("runNow:$id") {
            ScheduleRun(
                id = "run-$id",
                taskId = id,
                status = ScheduleRunStatus.Queued,
                scheduledAtMillis = 0L,
                startedAtMillis = null,
                finishedAtMillis = null,
                reason = null,
                sessionId = null,
            )
        }

    override suspend fun stop(id: String) {
        record("stop:$id") {}
    }

    override suspend fun history(id: String): List<ScheduleRun> = record("history:$id") { history }

    override suspend fun templates(): List<ScheduleTemplate> = record("templates") { templates }

    override suspend fun createFromTemplate(templateId: String): ScheduleTask =
        record("createFromTemplate:$templateId") { templateTask }

    override suspend fun projects(): List<ScheduleProjectChoice> = record("projects") { projects }

    override suspend fun models(): List<ModelGroup> = record("models") { models }
}

/** A task with one valid draft. Tests change only the fields they need. */
internal fun scheduleTask(
    id: String,
    title: String = id,
    enabled: Boolean = true,
    nextRunAtMillis: Long? = 100L,
    lastRunAtMillis: Long? = null,
    lastStatus: ScheduleRunStatus? = null,
): ScheduleTask =
    ScheduleTask(
        id = id,
        draft =
            ScheduleDraft(
                title = title,
                prompt = "Prompt for $id",
                projectId = "project",
                provider = "OPENAI",
                modelId = "model",
                recurrence = ScheduleRecurrence(ScheduleFrequency.Daily, 9, 0),
                timeZoneId = "UTC",
                requiresNetwork = false,
                permissionMode = SchedulePermission.Ask,
                maxSpendMinor = null,
            ),
        enabled = enabled,
        nextRunAtMillis = nextRunAtMillis,
        lastRunAtMillis = lastRunAtMillis,
        lastStatus = lastStatus,
        runningRunId = null,
    )
