package app.tether.scheduleplatform

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.content.ContextCompat
import app.tether.R
import app.tether.TetherApp
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.ScheduleRunView
import app.tether.core.generated.ScheduleTaskView
import app.tether.core.generated.SessionStatusView
import app.tether.core.generated.UsageRuntime
import app.tether.session.SessionConnection
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import java.util.concurrent.ConcurrentHashMap

/** Runs a due task in a visible foreground service and writes its durable outcome. */
class ScheduleRunService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val jobs = ConcurrentHashMap<String, Job>()
    private val connections = ConcurrentHashMap<String, SessionConnection>()
    private val notices = ScheduleRunNotices(this)

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val taskId = intent?.getStringExtra(EXTRA_TASK_ID)
        if (intent != null && taskId != null) {
            when (runCommand(intent.action, jobs.containsKey(taskId))) {
                RunCommand.Stop -> stopTask(taskId)
                RunCommand.Start -> startTask(taskId, intent.getStringExtra(EXTRA_RUN_ID))
                RunCommand.Ignore -> Unit
            }
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        connections.values.forEach { connection -> runCatching { connection.stop() } }
        scope.cancel()
        super.onDestroy()
    }

    /** Marks the durable run stopped, then interrupts the session and the job. */
    private fun stopTask(taskId: String) {
        scope.launch {
            connections[taskId]?.stop()
            runCatching {
                module().scheduleGateway.runtime.stop(
                    taskId,
                    System.currentTimeMillis(),
                )
            }
            jobs[taskId]?.cancel()
        }
    }

    private fun startTask(
        taskId: String,
        runId: String?,
    ) {
        startForeground(ScheduleRunNotices.notificationId(taskId), notices.running(taskId, null))
        val job =
            scope.launch(start = CoroutineStart.LAZY) {
                try {
                    execute(taskId, runId)
                } finally {
                    connections.remove(taskId)?.close()
                    jobs.remove(taskId)
                    if (jobs.isEmpty()) stopSelf()
                }
            }
        jobs[taskId] = job
        job.start()
    }

    private suspend fun execute(
        taskId: String,
        suppliedRunId: String?,
    ) {
        val run = claimRun(taskId, suppliedRunId) ?: return
        val module = module()
        module.launchInBackground { module.scheduleGateway.rescheduleAll() }
        if (isMissedRun(run.status)) {
            notices.finished(taskId, success = false)
            return
        }
        loadTask(taskId, run)?.let { task -> runTask(taskId, run, task) }
    }

    /** Claims the due run, or reads the run the caller named. Null means there is nothing to do. */
    private fun claimRun(
        taskId: String,
        suppliedRunId: String?,
    ): ScheduleRunView? {
        val runtime = module().scheduleGateway.runtime
        return try {
            if (suppliedRunId == null) {
                runtime.claimDue(taskId, System.currentTimeMillis())
            } else {
                runtime.history(taskId).firstOrNull { it.id == suppliedRunId }
            }
        } catch (_: Exception) {
            null
        }
    }

    /** Reads the task definition. A failure finishes the run as failed and returns null. */
    private fun loadTask(
        taskId: String,
        run: ScheduleRunView,
    ): ScheduleTaskView? =
        try {
            module().scheduleGateway.runtime.get(taskId)
        } catch (_: Exception) {
            finish(run, "failed", "Task definition unavailable", null)
            null
        }

    /** Checks the prerequisites, then runs the session. A blocked task never starts one. */
    private suspend fun runTask(
        taskId: String,
        run: ScheduleRunView,
        task: ScheduleTaskView,
    ) {
        notices.notifyRunning(taskId, task.draft.title)
        val blocked = ScheduleRunChecks(this, module()).failure(task.draft)
        if (blocked != null) {
            finish(run, "blocked", blocked, null)
            notices.finished(taskId, success = false)
            return
        }
        runSession(taskId, run, task)
    }

    /** Creates the session, sends the prompt, and records the terminal status. */
    private suspend fun runSession(
        taskId: String,
        run: ScheduleRunView,
        task: ScheduleTaskView,
    ) {
        val module = module()
        var sessionId: String? = null
        try {
            val provider = ProviderView.valueOf(task.draft.provider)
            sessionId =
                module.sessionGateway.createSession(
                    task.draft.projectId,
                    provider,
                    task.draft.modelId,
                )
            module.sessionGateway.setMode(sessionId, task.draft.permissionMode.toCoreMode())
            task.draft.maxSpendMinor?.let { minor ->
                val micros = Math.multiplyExact(minor.toLong(), MICROS_PER_MINOR)
                UsageRuntime(module.databasePath).setSessionBudget(sessionId, micros.toULong())
            }
            val connection =
                SessionConnection(
                    databasePath = module.databasePath,
                    vault = module.vault,
                    sessionId = sessionId,
                    workspacesRoot = module.workspacesRoot,
                    requireWorkspace = true,
                )
            connections[taskId] = connection
            val prompt = groundedPrompt(task.draft, module.databasePath)
            val status = runTurnAndWait(connection, prompt).toRunStatus()
            finish(run, status, approvalReason(status), sessionId)
            notices.finished(
                taskId,
                status == "completed",
                sessionId.takeIf { status == "waiting_approval" },
            )
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            finish(run, "failed", "Scheduled run failed; open the session for details", sessionId)
            notices.finished(taskId, success = false)
        }
    }

    private fun approvalReason(status: String): String? =
        if (status == "waiting_approval") getString(R.string.scheduled_approval_body) else null

    /** Sends [prompt] and waits until the session reaches a status that ends the run. */
    private suspend fun runTurnAndWait(
        connection: SessionConnection,
        prompt: String,
    ): SessionStatusView =
        coroutineScope {
            val terminal =
                async(start = CoroutineStart.UNDISPATCHED) {
                    connection.changes.first { event -> event.endsRun() }
                }
            try {
                connection.send(prompt)
                awaitTerminalStatus(connection, terminal)
            } finally {
                terminal.cancel()
            }
        }

    /** Polls the session status until a turn has run and then reached a terminal status. */
    private suspend fun awaitTerminalStatus(
        connection: SessionConnection,
        terminal: Deferred<CoreEventView>,
    ): SessionStatusView {
        var observedActive = false
        while (true) {
            if (terminal.isCompleted) {
                terminal.await()
                return connection.status()
            }
            val status = connection.status()
            if (status !in TERMINAL_STATUSES) observedActive = true
            if (turnEnded(observedActive, status)) return status
            delay(STATUS_POLL_MILLIS)
        }
    }

    private fun finish(
        run: ScheduleRunView,
        status: String,
        reason: String?,
        sessionId: String?,
    ) {
        runCatching {
            module().scheduleGateway.runtime.finishRun(
                run.id,
                status,
                reason,
                sessionId,
                System.currentTimeMillis(),
            )
        }
    }

    private fun module() = (application as TetherApp).module

    companion object {
        internal const val ACTION_STOP = "app.tether.schedule.STOP"
        internal const val ACTION_RUN = "app.tether.schedule.RUN"
        private const val EXTRA_RUN_ID = "run_id"
        private const val MICROS_PER_MINOR = 10_000L
        private const val STATUS_POLL_MILLIS = 500L

        /** An event that ends a turn. Idle is not an end: the turn may still be starting. */
        private fun CoreEventView.endsRun(): Boolean =
            when (this) {
                is CoreEventView.TurnFinished,
                is CoreEventView.TurnFailed,
                is CoreEventView.TurnInterrupted,
                -> true
                is CoreEventView.SessionUpdated -> sessionEndsRun(status)
                else -> false
            }

        /** Starts the foreground runner. Returns false when Android refuses a background launch. */
        fun start(
            context: Context,
            taskId: String,
            runId: String? = null,
        ): Boolean =
            try {
                val intent =
                    Intent(context, ScheduleRunService::class.java)
                        .setAction(ACTION_RUN)
                        .putExtra(EXTRA_TASK_ID, taskId)
                        .putExtra(EXTRA_RUN_ID, runId)
                ContextCompat.startForegroundService(context, intent)
                true
            } catch (_: RuntimeException) {
                false
            }

        /** Interrupts a currently running task after the durable run is marked stopped. */
        fun stop(
            context: Context,
            taskId: String,
        ) {
            context.startService(
                Intent(context, ScheduleRunService::class.java)
                    .setAction(ACTION_STOP)
                    .putExtra(EXTRA_TASK_ID, taskId),
            )
        }
    }
}

/** The session statuses that stop a turn from running. Idle is one of them. */
internal val TERMINAL_STATUSES =
    setOf(
        SessionStatusView.IDLE,
        SessionStatusView.AWAITING_APPROVAL,
        SessionStatusView.PAUSED,
        SessionStatusView.FAILED,
        SessionStatusView.INTERRUPTED,
    )

/** What the service does with a start or stop command. */
internal enum class RunCommand { Stop, Start, Ignore }

/**
 * Stop always stops. Run starts a task only when it is not already running, so a duplicate
 * trigger never starts a second copy of the same work.
 */
internal fun runCommand(
    action: String?,
    alreadyRunning: Boolean,
): RunCommand =
    when {
        action == ScheduleRunService.ACTION_STOP -> RunCommand.Stop
        action == ScheduleRunService.ACTION_RUN && !alreadyRunning -> RunCommand.Start
        else -> RunCommand.Ignore
    }

/** A run the store marked missed. It does no work; it only reports a failure. */
internal fun isMissedRun(status: String): Boolean = status == "missed"

/** True once a turn has been seen active and the session then reports a terminal status. */
internal fun turnEnded(
    observedActive: Boolean,
    status: SessionStatusView,
): Boolean = observedActive && status in TERMINAL_STATUSES

/** A session status update that ends the run. Idle alone does not end it. */
internal fun sessionEndsRun(status: SessionStatusView): Boolean =
    status in TERMINAL_STATUSES && status != SessionStatusView.IDLE

/** Maps the session status at the end of a turn to the durable run status. */
internal fun SessionStatusView.toRunStatus(): String =
    when (this) {
        SessionStatusView.AWAITING_APPROVAL -> "waiting_approval"
        SessionStatusView.PAUSED -> "blocked"
        SessionStatusView.FAILED -> "failed"
        SessionStatusView.INTERRUPTED -> "stopped"
        SessionStatusView.IDLE -> "completed"
        else -> "failed"
    }

internal fun String.toCoreMode(): PermissionModeView =
    when (this) {
        "plan" -> PermissionModeView.PLAN
        "accept_edits" -> PermissionModeView.ACCEPT_EDITS
        else -> PermissionModeView.ASK
    }
