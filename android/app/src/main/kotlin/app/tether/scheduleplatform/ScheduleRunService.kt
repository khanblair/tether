package app.tether.scheduleplatform

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.content.ContextCompat
import app.tether.R
import app.tether.TetherApp
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.ProviderView
import app.tether.core.generated.ScheduleRunView
import app.tether.core.generated.ScheduleTaskView
import app.tether.core.generated.SessionStatusView
import app.tether.core.generated.UsageRuntime
import app.tether.session.BypassGrants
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
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import java.util.concurrent.ConcurrentHashMap

/** Runs a due task in a visible foreground service and writes its durable outcome. */
class ScheduleRunService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val jobs = ConcurrentHashMap<String, Job>()
    private val connections = ConcurrentHashMap<String, SessionConnection>()
    private lateinit var notices: ScheduleRunNotices

    // The base context is attached after construction, so the notices wait for onCreate.
    override fun onCreate() {
        super.onCreate()
        notices = ScheduleRunNotices(this)
    }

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
            notices.finished(RunResult(taskId, success = false))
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
            notices.finished(RunResult(taskId, task.draft.title, success = false, reason = blocked))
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
            val chat = task.draft.projectId.isBlank()
            sessionId =
                if (chat) {
                    module.sessionGateway.createScheduledChatSession(provider, task.draft.modelId)
                } else {
                    module.sessionGateway.createScheduledSession(
                        task.draft.projectId,
                        provider,
                        task.draft.modelId,
                    )
                }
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
                    requireWorkspace = !chat,
                )
            connections[taskId] = connection
            val prompt = groundedPrompt(task.draft, module.databasePath)
            val bypass = task.draft.permissionMode.runsInBypass()
            val outcome = runTurn(connection, prompt, bypass)
            val status = outcome.status.toRunStatus()
            finish(run, status, approvalReason(status) ?: failureNote(outcome.failure), sessionId)
            notices.finished(resultOf(task, status, outcome, connection))
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            finish(run, "failed", "Scheduled run failed; open the session for details", sessionId)
            val reason = getString(R.string.scheduled_failed_reason)
            notices.finished(
                RunResult(taskId, task.draft.title, false, sessionId = sessionId, reason = reason),
            )
        }
    }

    /**
     * The result notice of a run that reached a terminal status. A finished run tells what it did
     * in its last reply. A run that failed or waits for approval tells why, because its last
     * reply is only the middle of the work.
     */
    private fun resultOf(
        task: ScheduleTaskView,
        status: String,
        outcome: TurnOutcome,
        connection: SessionConnection,
    ): RunResult {
        val completed = status == "completed"
        return RunResult(
            taskId = task.id,
            taskTitle = task.draft.title,
            success = completed,
            awaitingApproval = status == "waiting_approval",
            sessionId = connection.sessionId,
            reply = if (completed) runCatching { connection.lastReply() }.getOrDefault("") else "",
            reason = approvalReason(status) ?: failureNote(outcome.failure),
        )
    }

    /**
     * Runs the turn. A Bypass task, in a project or in a chat, turns Bypass on first and grants it
     * for this app run. The session keeps its saved Bypass reminder, so the finished run opens in
     * Bypass with no question. After an app restart the grant is gone and the usual unlock asks.
     */
    private suspend fun runTurn(
        connection: SessionConnection,
        prompt: String,
        bypass: Boolean,
    ): TurnOutcome {
        if (bypass) {
            connection.settings.enableBypass(connection.sessionId)
            BypassGrants.grant(connection.sessionId)
        }
        return runTurnAndWait(connection, prompt, bypass)
    }

    private fun approvalReason(status: String): String? =
        if (status == "waiting_approval") getString(R.string.scheduled_approval_body) else null

    /**
     * Sends [prompt] and waits until the session reaches a status that ends the run. A run that
     * [refusesApprovals] (Bypass) never stops for an approval: the few calls Bypass still asks
     * about are refused and the turn goes on.
     */
    private suspend fun runTurnAndWait(
        connection: SessionConnection,
        prompt: String,
        refusesApprovals: Boolean,
    ): TurnOutcome =
        coroutineScope {
            val terminal =
                async(start = CoroutineStart.UNDISPATCHED) {
                    connection.changes.first { event -> event.endsRun(refusesApprovals) }
                }
            val failure =
                async(start = CoroutineStart.UNDISPATCHED) {
                    val failed = connection.changes.filterIsInstance<CoreEventView.TurnFailed>()
                    failed.first().error.message
                }
            try {
                connection.send(prompt)
                val status = awaitTerminalStatus(connection, terminal, refusesApprovals)
                val message =
                    if (status == SessionStatusView.FAILED) {
                        withTimeoutOrNull(FAILURE_WAIT_MILLIS) { failure.await() }
                    } else {
                        null
                    }
                TurnOutcome(status, message)
            } finally {
                terminal.cancel()
                failure.cancel()
            }
        }

    /** Polls the session status until a turn has run and then reached a terminal status. */
    private suspend fun awaitTerminalStatus(
        connection: SessionConnection,
        terminal: Deferred<CoreEventView>,
        refusesApprovals: Boolean,
    ): SessionStatusView {
        val poll = RunPoll(refusesApprovals)
        while (true) {
            if (terminal.isCompleted) {
                terminal.await()
                return connection.status()
            }
            poll.next(connection.status()) { refuseApprovals(connection) }?.let { return it }
            delay(STATUS_POLL_MILLIS)
        }
    }

    /** Denies every call waiting for approval, with a reason the agent reads. Returns the count. */
    private fun refuseApprovals(connection: SessionConnection): Int =
        runCatching {
            val reason = getString(R.string.scheduled_approval_refused)
            val waiting = connection.agent.pendingApprovals(connection.sessionId)
            waiting.forEach { call ->
                connection.agent.deny(connection.sessionId, call.toolCallId, reason)
            }
            waiting.size
        }.getOrDefault(0)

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

        /** How long a failed run waits for the failure event, which can come after the status. */
        private const val FAILURE_WAIT_MILLIS = 2_000L

        /** An event that ends a turn. Idle is not an end: the turn may still be starting. */
        private fun CoreEventView.endsRun(refusesApprovals: Boolean): Boolean =
            when (this) {
                is CoreEventView.TurnFinished,
                is CoreEventView.TurnFailed,
                is CoreEventView.TurnInterrupted,
                -> true
                is CoreEventView.SessionUpdated -> sessionEndsRun(status, refusesApprovals)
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
